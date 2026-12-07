package org.sid.browser

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.webkit.GeolocationPermissions
import android.webkit.PermissionRequest
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.ContextCompat
import uniffi.sid_mobile.MobileLibrary
import uniffi.sid_mobile.MobilePermission
import uniffi.sid_mobile.MobilePermissionState
import uniffi.sid_mobile.displayHost

/** A question about a site's camera, microphone or location that waits for the person's answer. */
internal class PermissionAsk(
    /** What cancels it: the web view's request object or the page. */
    val token: Any,
    val host: String,
    val permissions: List<MobilePermission>,
    val canRemember: Boolean,
    val answer: (allow: Boolean, remember: Boolean) -> Unit,
)

/**
 * Site permission requests from pages: a remembered answer decides at once, anything else asks, and an
 * allowance then asks Android for the runtime permission. A private tab remembers nothing.
 */
internal class PermissionBroker(
    private val context: Context,
    private val library: MobileLibrary,
    private val platform: () -> Platform?,
    private val remembered: () -> Unit,
) {
    /** The question on the screen now. Compose state. */
    var current by mutableStateOf<PermissionAsk?>(null)
        private set

    private val waiting = ArrayDeque<PermissionAsk>()

    fun request(page: PageView, request: PermissionRequest) {
        val wanted = ArrayList<MobilePermission>()
        for (resource in request.resources) {
            val permission = when (resource) {
                PermissionRequest.RESOURCE_VIDEO_CAPTURE -> MobilePermission.CAMERA
                PermissionRequest.RESOURCE_AUDIO_CAPTURE -> MobilePermission.MICROPHONE
                else -> null
            }
            if (permission != null && permission !in wanted) wanted.add(permission)
        }
        if (wanted.isEmpty()) {
            request.deny()
            return
        }
        resolve(request.origin.toString(), wanted, page.isPrivate, request) { granted ->
            val resources = granted.map { permission ->
                if (permission == MobilePermission.CAMERA) {
                    PermissionRequest.RESOURCE_VIDEO_CAPTURE
                } else {
                    PermissionRequest.RESOURCE_AUDIO_CAPTURE
                }
            }
            try {
                if (resources.isEmpty()) request.deny() else request.grant(resources.toTypedArray())
            } catch (error: RuntimeException) {
                // The page went away while the question was open.
            }
        }
    }

    fun geolocation(page: PageView, origin: String, callback: GeolocationPermissions.Callback) {
        resolve(origin, listOf(MobilePermission.LOCATION), page.isPrivate, page) { granted ->
            try {
                callback.invoke(origin, granted.isNotEmpty(), false)
            } catch (error: RuntimeException) {
                // The page went away while the question was open.
            }
        }
    }

    /** The page withdrew its request (it was closed or moved on). */
    fun cancel(token: Any) {
        waiting.removeAll { ask -> ask.token === token }
        if (current?.token === token) current = waiting.removeFirstOrNull()
    }

    /** The person chose in the dialog. */
    fun decide(allow: Boolean, remember: Boolean) {
        val ask = current ?: return
        current = waiting.removeFirstOrNull()
        ask.answer(allow, remember)
    }

    /** The dialog was dismissed without a choice: the same as Block, and nothing is remembered. */
    fun dismiss() = decide(allow = false, remember = false)

    private fun resolve(
        origin: String,
        wanted: List<MobilePermission>,
        inPrivate: Boolean,
        token: Any,
        finish: (List<MobilePermission>) -> Unit,
    ) {
        val states = wanted.map { permission -> library.permissionState(origin, permission, inPrivate) }
        if (states.any { state -> state == MobilePermissionState.BLOCK }) {
            finish(emptyList())
            return
        }
        if (states.all { state -> state == MobilePermissionState.ALLOW }) {
            grantFromAndroid(wanted, finish)
            return
        }
        val host = displayHost(origin).ifEmpty { origin }
        ask(
            PermissionAsk(token, host, wanted, canRemember = !inPrivate) { allow, remember ->
                if (remember && !inPrivate) {
                    val state = if (allow) MobilePermissionState.ALLOW else MobilePermissionState.BLOCK
                    wanted.forEach { permission -> library.setPermissionState(origin, permission, state) }
                    remembered()
                }
                if (allow) grantFromAndroid(wanted, finish) else finish(emptyList())
            },
        )
    }

    private fun ask(question: PermissionAsk) {
        if (current == null) current = question else waiting.addLast(question)
    }

    /** Android's own runtime permission comes next: ask for what the app does not have yet. */
    private fun grantFromAndroid(wanted: List<MobilePermission>, finish: (List<MobilePermission>) -> Unit) {
        val missing = wanted.flatMap { permission -> androidNames(permission) }
            .filter { name -> !held(name) }
            .distinct()
        if (missing.isEmpty()) {
            finish(wanted)
            return
        }
        val screen = platform()
        if (screen == null) {
            finish(emptyList())
            return
        }
        screen.requestPermissions(missing.toTypedArray()) {
            finish(wanted.filter { permission -> androidNames(permission).any { name -> held(name) } })
        }
    }

    private fun held(name: String): Boolean =
        ContextCompat.checkSelfPermission(context, name) == PackageManager.PERMISSION_GRANTED

    private fun androidNames(permission: MobilePermission): List<String> = when (permission) {
        MobilePermission.CAMERA -> listOf(Manifest.permission.CAMERA)
        MobilePermission.MICROPHONE -> listOf(Manifest.permission.RECORD_AUDIO)
        MobilePermission.LOCATION ->
            listOf(Manifest.permission.ACCESS_FINE_LOCATION, Manifest.permission.ACCESS_COARSE_LOCATION)
    }
}
