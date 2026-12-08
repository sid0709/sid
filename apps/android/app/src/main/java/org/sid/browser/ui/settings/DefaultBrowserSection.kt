package org.sid.browser.ui.settings

import android.app.role.RoleManager
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.os.Build
import android.provider.Settings
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.annotation.RequiresApi
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import org.sid.browser.R
import org.sid.browser.ui.sid

/** Whether Sid can be asked to be the default browser, already is, or has to be set in the system settings. */
private enum class BrowserRole { Held, Requestable, Unavailable }

@RequiresApi(Build.VERSION_CODES.Q)
private fun roleOf(context: Context): BrowserRole {
    val manager = context.getSystemService(RoleManager::class.java) ?: return BrowserRole.Unavailable
    return when {
        !manager.isRoleAvailable(RoleManager.ROLE_BROWSER) -> BrowserRole.Unavailable
        manager.isRoleHeld(RoleManager.ROLE_BROWSER) -> BrowserRole.Held
        else -> BrowserRole.Requestable
    }
}

private fun currentRole(context: Context): BrowserRole =
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) roleOf(context) else BrowserRole.Unavailable

@RequiresApi(Build.VERSION_CODES.Q)
private fun requestIntent(context: Context): Intent? =
    context.getSystemService(RoleManager::class.java)?.createRequestRoleIntent(RoleManager.ROLE_BROWSER)

/** Opens the system's list of default apps; the general settings when this device has none. */
private fun openDefaultAppsSettings(context: Context) {
    try {
        context.startActivity(Intent(Settings.ACTION_MANAGE_DEFAULT_APPS_SETTINGS))
    } catch (error: ActivityNotFoundException) {
        try {
            context.startActivity(Intent(Settings.ACTION_SETTINGS))
        } catch (second: ActivityNotFoundException) {
            // No settings app at all: nothing more to offer.
        }
    }
}

/** Makes Sid the default browser: the system's own dialog on Android 10 and later, else its settings. */
@Composable
internal fun DefaultBrowserSection() {
    val context = LocalContext.current
    var checks by remember { mutableIntStateOf(0) }
    val role = remember(checks) { currentRole(context) }
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.StartActivityForResult()) {
        checks += 1
    }
    SettingsText(
        text = stringResource(R.string.settings_default_explanation),
        modifier = Modifier.padding(start = 4.dp, end = 4.dp, bottom = 16.dp),
        lineHeight = 1.55f,
    )
    when (role) {
        BrowserRole.Held -> SettingsCard {
            SettingsRow(
                title = stringResource(R.string.settings_default_held),
                icon = "check",
                iconTint = sid.ok,
            )
        }
        BrowserRole.Requestable -> SettingsButton(
            text = stringResource(R.string.settings_default_request),
            onClick = {
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                    val intent = requestIntent(context)
                    if (intent != null) launcher.launch(intent)
                }
            },
            look = ButtonLook.Primary,
        )
        BrowserRole.Unavailable -> {
            SettingsButton(
                text = stringResource(R.string.settings_default_open_settings),
                onClick = { openDefaultAppsSettings(context) },
                look = ButtonLook.Primary,
            )
            SettingsNote(stringResource(R.string.settings_default_settings_hint))
        }
    }
}
