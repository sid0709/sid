package org.sid.browser

import android.Manifest
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.content.ContextCompat
import androidx.annotation.StringRes
import androidx.work.Constraints
import androidx.work.CoroutineWorker
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.NetworkType
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.WorkerParameters
import java.util.concurrent.TimeUnit
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.withContext
import uniffi.sid_mobile.MobileAccount
import uniffi.sid_mobile.MobileAccountSecrets
import uniffi.sid_mobile.MobileInboxTab
import uniffi.sid_mobile.MobileLibrarySyncChoices
import uniffi.sid_mobile.MobileOpenTab
import uniffi.sid_mobile.SyncException
import uniffi.sid_mobile.isWebPage
import uniffi.sid_mobile.syncEnabled

internal data class AccountUiState(
    val email: String? = null,
    val server: String? = null,
    val sharedTabs: Boolean = false,
    val notifications: Boolean = false,
    val received: List<MobileInboxTab> = emptyList(),
    val libraryCollections: Set<LibrarySyncCollection> = emptySet(),
    val libraryRevision: Long = 0,
)

internal enum class LibrarySyncCollection(val preference: String, @StringRes val title: Int) {
    Bookmarks("sync-bookmarks", R.string.sync_library_bookmarks),
    History("sync-history", R.string.sync_library_history),
    ReadingList("sync-reading-list", R.string.sync_library_reading_list),
}

/** One regular-profile account shared by the UI and Android's background sync worker. */
internal class AndroidAccount private constructor(private val context: Context) {
    private val preferences = context.getSharedPreferences("account-options", Context.MODE_PRIVATE)
    private val secrets = AccountSecrets(context)
    private val _state = MutableStateFlow(
        AccountUiState(
            sharedTabs = preferences.getBoolean("share-open-tabs", false),
            notifications = preferences.getBoolean("received-notifications", false),
            libraryCollections = LibrarySyncCollection.entries.filterTo(linkedSetOf()) {
                preferences.getBoolean(it.preference, false)
            },
        ),
    )
    val state = _state.asStateFlow()
    val bridge = MobileAccount(AccountHttp(), object : MobileAccountSecrets {
        override fun load(): ByteArray = try {
            secrets.read() ?: ByteArray(0)
        } catch (_: Exception) {
            throw SyncException.Unavailable()
        }

        override fun save(bytes: ByteArray) {
            try {
                if (bytes.isEmpty()) secrets.clear() else secrets.write(bytes)
            } catch (_: Exception) {
                throw SyncException.Unavailable()
            } finally {
                bytes.fill(0)
            }
        }
    }, Build.MODEL.ifBlank { "Android" }, "android")

    @Volatile var privateMode = false
    private var resumed = false

    @Synchronized
    fun resume() {
        if (privateMode || resumed) return
        try {
            bridge.resume()
        } catch (_: SyncException.NotSignedIn) {
            // First use has no credentials to restore.
        }
        resumed = true
        updateView()
        if (_state.value.email != null) scheduleSync()
    }

    @Synchronized
    fun signIn(server: String, email: String, password: String) {
        requireRegularProfile()
        bridge.signIn(server, email, password)
        signedIn()
    }

    @Synchronized
    fun register(server: String, email: String, password: String): String {
        requireRegularProfile()
        val recovery = bridge.register(server, email, password)
        signedIn()
        return recovery
    }

    @Synchronized
    fun recover(server: String, email: String, recoveryKey: String, password: String) {
        requireRegularProfile()
        bridge.recover(server, email, recoveryKey, password)
        signedIn()
    }

    @Synchronized
    fun signOut() {
        requireRegularProfile()
        try {
            bridge.signOut()
        } finally {
            updateView()
        }
    }

    private fun clearAccountOptions() {
        preferences.edit().clear().apply()
        _state.value = AccountUiState()
        WorkManager.getInstance(context).cancelUniqueWork(WORK_NAME)
        context.getSystemService(NotificationManager::class.java)?.cancel(INBOX_NOTIFICATION)
    }

    @Synchronized
    fun shareTabs(enabled: Boolean) {
        requireRegularProfile()
        preferences.edit()
            .putBoolean("share-open-tabs", enabled)
            .putBoolean("clear-shared-tabs", !enabled)
            .apply()
        _state.value = _state.value.copy(sharedTabs = enabled)
        clearSharedTabsIfRequested()
    }

    @Synchronized
    fun notifications(enabled: Boolean) {
        preferences.edit().putBoolean("received-notifications", enabled).apply()
        _state.value = _state.value.copy(notifications = enabled)
        if (!enabled) context.getSystemService(NotificationManager::class.java)?.cancel(INBOX_NOTIFICATION)
    }

    @Synchronized
    fun syncCollection(collection: LibrarySyncCollection, enabled: Boolean) {
        requireRegularProfile()
        preferences.edit().putBoolean(collection.preference, enabled).apply()
        val current = _state.value.libraryCollections
        _state.value = _state.value.copy(libraryCollections = if (enabled) current + collection else current - collection)
    }

    @Synchronized
    fun sync(tabs: List<MobileOpenTab>? = null) {
        if (privateMode) return
        resume()
        if (_state.value.email == null) return
        try {
            syncEnabledCollections(tabs)
        } finally {
            updateView()
        }
    }

    private fun syncEnabledCollections(tabs: List<MobileOpenTab>?) {
        clearSharedTabsIfRequested()
        val publish = tabs != null && _state.value.sharedTabs
        val inbox = bridge.refresh(tabs.orEmpty(), publish).filter { isWebPage(it.address) }
        _state.value = _state.value.copy(received = inbox)
        if (_state.value.notifications && !privateMode) notifyReceived(inbox)
        val collections = _state.value.libraryCollections
        if (!privateMode && collections.isNotEmpty()) {
            val choices = MobileLibrarySyncChoices(
                bookmarks = LibrarySyncCollection.Bookmarks in collections,
                history = LibrarySyncCollection.History in collections,
                readingList = LibrarySyncCollection.ReadingList in collections,
            )
            if (bridge.refreshLibrary(BrowserLibrary.get(context), choices)) {
                _state.value = _state.value.copy(libraryRevision = _state.value.libraryRevision + 1)
            }
        }
    }

    @Synchronized
    fun acknowledge(id: String) {
        requireRegularProfile()
        bridge.acknowledge(id)
        _state.value = _state.value.copy(received = _state.value.received.filterNot { it.id == id })
        if (_state.value.received.isEmpty()) {
            context.getSystemService(NotificationManager::class.java)?.cancel(INBOX_NOTIFICATION)
        }
    }

    private fun requireRegularProfile() {
        if (privateMode) throw SyncException.Unavailable()
    }

    private fun signedIn() {
        resumed = true
        updateView()
        scheduleSync()
    }

    private fun updateView() {
        val view = bridge.view()
        if (view.email == null) {
            if (_state.value.email != null || preferences.all.isNotEmpty()) clearAccountOptions()
        } else {
            _state.value = _state.value.copy(email = view.email, server = view.server)
        }
    }

    private fun clearSharedTabsIfRequested() {
        if (preferences.getBoolean("clear-shared-tabs", false)) {
            bridge.clearSharedTabs()
            preferences.edit().remove("clear-shared-tabs").apply()
        }
    }

    private fun scheduleSync() {
        val network = Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build()
        val request = PeriodicWorkRequestBuilder<SidAccountSyncWorker>(15, TimeUnit.MINUTES)
            .setConstraints(network)
            .build()
        WorkManager.getInstance(context).enqueueUniquePeriodicWork(WORK_NAME, ExistingPeriodicWorkPolicy.KEEP, request)
    }

    private fun notifyReceived(inbox: List<MobileInboxTab>) {
        if (Build.VERSION.SDK_INT >= 33 &&
            ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
        ) return
        val manager = context.getSystemService(NotificationManager::class.java) ?: return
        if (!manager.areNotificationsEnabled()) return
        val previous = preferences.getStringSet("notified-tab-ids", emptySet()).orEmpty()
        val current = inbox.mapTo(HashSet()) { it.id }
        if (current.all { it in previous }) return
        manager.createNotificationChannel(
            NotificationChannel(INBOX_CHANNEL, context.getString(R.string.sync_received_title), NotificationManager.IMPORTANCE_DEFAULT),
        )
        val intent = Intent(context, MainActivity::class.java).setAction(OPEN_INBOX)
        val open = PendingIntent.getActivity(context, 0, intent, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
        manager.notify(
            INBOX_NOTIFICATION,
            NotificationCompat.Builder(context, INBOX_CHANNEL)
                .setSmallIcon(R.drawable.ic_sync_received)
                .setContentTitle(context.getString(R.string.sync_received_title))
                .setContentText(context.getString(R.string.sync_received_notification))
                .setContentIntent(open)
                .setVisibility(NotificationCompat.VISIBILITY_PRIVATE)
                .setOnlyAlertOnce(true)
                .setAutoCancel(true)
                .build(),
        )
        preferences.edit().putStringSet("notified-tab-ids", current).apply()
    }

    companion object {
        const val OPEN_INBOX = "org.sid.browser.ACCOUNT_INBOX"
        private const val WORK_NAME = "sid-account-sync"
        private const val INBOX_CHANNEL = "sid-received-tabs"
        private const val INBOX_NOTIFICATION = 4_510
        private var instance: AndroidAccount? = null

        @Synchronized
        fun get(context: Context): AndroidAccount? {
            if (!syncEnabled()) return null
            return instance ?: AndroidAccount(context.applicationContext).also { instance = it }
        }
    }
}

class SidAccountSyncWorker(context: Context, params: WorkerParameters) : CoroutineWorker(context, params) {
    override suspend fun doWork(): Result = withContext(Dispatchers.IO) {
        try {
            AndroidAccount.get(applicationContext)?.sync()
            Result.success()
        } catch (_: SyncException.Unavailable) {
            Result.retry()
        } catch (_: SyncException.NotSignedIn) {
            Result.success()
        } catch (_: SyncException.Failed) {
            Result.failure()
        }
    }
}
