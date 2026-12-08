package org.sid.browser.ui.settings

import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.sid.browser.R
import org.sid.browser.ui.sid

/** What the sign-in form is about to ask the account to do. */
internal enum class AccountAction { SignIn, Register, Recover }

/**
 * The form of a signed-out account: the fields as rows of a card, the main button under it and, under that, the
 * other things the person can do (create an account, recover one, or go back to signing in). The password and the
 * key are handed over once and cleared from the form.
 */
@Composable
internal fun SignInForm(
    defaultServer: String,
    busy: Boolean,
    onSubmit: (AccountAction, String, String, String, String) -> Unit,
) {
    var server by remember(defaultServer) { mutableStateOf(defaultServer) }
    var email by remember { mutableStateOf("") }
    var password by remember { mutableStateOf("") }
    var key by remember { mutableStateOf("") }
    var action by remember { mutableStateOf(AccountAction.SignIn) }
    val submit = {
        val suppliedPassword = password
        val suppliedKey = key.trim()
        password = ""
        key = ""
        onSubmit(action, server.trim(), email.trim(), suppliedPassword, suppliedKey)
    }
    SettingsGroup {
        SettingsCard {
            FieldRow(stringResource(R.string.sync_server), server, { server = it }, !busy, KeyboardType.Uri)
            FieldRow(stringResource(R.string.sync_email), email, { email = it }, !busy, KeyboardType.Email)
            if (action == AccountAction.Recover) {
                FieldRow(
                    label = stringResource(R.string.sync_recovery_key),
                    value = key,
                    onChange = { key = it },
                    enabled = !busy,
                    keyboardType = KeyboardType.Text,
                    secret = true,
                )
            }
            FieldRow(
                label = stringResource(
                    if (action == AccountAction.Recover) R.string.sync_new_password else R.string.sync_password,
                ),
                value = password,
                onChange = { password = it },
                enabled = !busy,
                keyboardType = KeyboardType.Password,
                secret = true,
            )
        }
    }
    val ready = !busy && server.isNotBlank() && email.isNotBlank() && password.isNotEmpty() &&
        (action != AccountAction.Recover || key.isNotBlank())
    SettingsButton(
        text = stringResource(
            when (action) {
                AccountAction.SignIn -> R.string.sync_sign_in
                AccountAction.Register -> R.string.sync_create_account
                AccountAction.Recover -> R.string.sync_recover_account
            },
        ),
        onClick = submit,
        look = ButtonLook.Primary,
        enabled = ready,
    )
    Row(Modifier.fillMaxWidth().padding(top = 8.dp), horizontalArrangement = Arrangement.Center) {
        if (action == AccountAction.SignIn) {
            SettingsTextButton(
                text = stringResource(R.string.sync_create_account),
                onClick = { action = AccountAction.Register },
                enabled = !busy,
            )
            SettingsTextButton(
                text = stringResource(R.string.sync_recover_account),
                onClick = { action = AccountAction.Recover },
                enabled = !busy,
            )
        } else {
            SettingsTextButton(
                text = stringResource(R.string.sync_sign_in),
                onClick = {
                    action = AccountAction.SignIn
                    key = ""
                },
                enabled = !busy,
            )
        }
    }
}

/** One field of the form: its label in small muted type over the text; a tap anywhere in the row types in it. */
@Composable
private fun FieldRow(
    label: String,
    value: String,
    onChange: (String) -> Unit,
    enabled: Boolean,
    keyboardType: KeyboardType,
    secret: Boolean = false,
) {
    val focus = remember { FocusRequester() }
    val ink = sid.ink
    SettingsStaticRow(
        modifier = Modifier.pointerInput(enabled) { detectTapGestures { if (enabled) focus.requestFocus() } },
        minHeight = 60.dp,
        dimmed = !enabled,
    ) {
        Column(Modifier.weight(1f)) {
            SettingsText(label, Modifier.clearAndSetSemantics { }, size = 12.5f, color = sid.muted)
            BasicTextField(
                value = value,
                onValueChange = onChange,
                modifier = Modifier.fillMaxWidth().focusRequester(focus).semantics { contentDescription = label },
                enabled = enabled,
                textStyle = TextStyle(color = ink, fontSize = 16.sp),
                keyboardOptions = KeyboardOptions(keyboardType = keyboardType),
                singleLine = true,
                visualTransformation = if (secret) PasswordVisualTransformation() else VisualTransformation.None,
                cursorBrush = SolidColor(sid.accent),
            )
        }
    }
}
