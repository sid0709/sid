package org.sid.browser.ui.settings

import android.content.Context
import android.content.pm.PackageInfo
import android.content.pm.PackageManager
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.core.content.pm.PackageInfoCompat
import org.sid.browser.R
import org.sid.browser.agent.SidMark
import org.sid.browser.ui.sid

@Suppress("DEPRECATION")
private fun packageInfoOf(context: Context): PackageInfo? =
    try {
        context.packageManager.getPackageInfo(context.packageName, 0)
    } catch (error: PackageManager.NameNotFoundException) {
        null
    }

/** The version name of the installed app, or an empty text when it cannot be read. */
internal fun settingsVersionName(context: Context): String =
    packageInfoOf(context)?.versionName.orEmpty()

/** The name, the version and where the code comes from. */
@Composable
internal fun AboutSection() {
    val context = LocalContext.current
    val info = remember { packageInfoOf(context) }
    Column(
        Modifier.fillMaxWidth().padding(top = 12.dp, bottom = 24.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        SidMark(width = 44.dp, tint = sid.brand)
        Column(Modifier.padding(top = 12.dp), horizontalAlignment = Alignment.CenterHorizontally) {
            SettingsText(
                text = stringResource(R.string.app_name),
                size = 28f,
                weight = 760,
                spacing = -.025f,
                align = TextAlign.Center,
            )
            if (info != null) {
                SettingsText(
                    text = stringResource(
                        R.string.settings_about_version,
                        info.versionName.orEmpty(),
                        PackageInfoCompat.getLongVersionCode(info),
                    ),
                    size = 13f,
                    color = sid.muted,
                    align = TextAlign.Center,
                )
            }
        }
    }
    SettingsGroup {
        SettingsCard {
            SettingsRow(title = stringResource(R.string.settings_about_core))
        }
        SettingsNote(stringResource(R.string.settings_about_licenses))
    }
}
