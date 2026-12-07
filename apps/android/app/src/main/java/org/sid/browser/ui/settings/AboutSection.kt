package org.sid.browser.ui.settings

import android.content.Context
import android.content.pm.PackageInfo
import android.content.pm.PackageManager
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.core.content.pm.PackageInfoCompat
import org.sid.browser.R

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
    Column(Modifier.padding(16.dp)) {
        Text(
            text = stringResource(R.string.app_name),
            style = MaterialTheme.typography.headlineMedium,
        )
        if (info != null) {
            Text(
                text = stringResource(
                    R.string.settings_about_version,
                    info.versionName.orEmpty(),
                    PackageInfoCompat.getLongVersionCode(info),
                ),
                style = MaterialTheme.typography.bodyLarge,
            )
        }
        Spacer(Modifier.height(16.dp))
        Text(
            text = stringResource(R.string.settings_about_core),
            style = MaterialTheme.typography.bodyLarge,
        )
        Spacer(Modifier.height(12.dp))
        Text(
            text = stringResource(R.string.settings_about_licenses),
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}
