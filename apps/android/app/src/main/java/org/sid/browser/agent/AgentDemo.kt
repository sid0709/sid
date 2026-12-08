package org.sid.browser.agent

import android.content.Context
import android.content.Intent
import android.graphics.Color as AndroidColor
import android.graphics.drawable.ColorDrawable
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp

/**
 * The agent home as a design demo: every screen of the prototype with sample data, no logic behind it. It opens from
 * the "Agent" chip of the tab switcher (straight into the home) or from its own launcher icon (the index of screens).
 * Review a single screen directly with `adb shell am start -n org.sid.browser/.agent.AgentDemoActivity --es demo xray`.
 */
class AgentDemoActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.dark(AndroidColor.TRANSPARENT),
            navigationBarStyle = SystemBarStyle.dark(AndroidColor.TRANSPARENT),
        )
        window.setBackgroundDrawable(ColorDrawable(0xFF060A14.toInt()))
        val direct = Scene.of(intent.getStringExtra(EXTRA_DEMO))
        setContent { DemoRoot(direct) { finish() } }
    }

    companion object {
        const val EXTRA_DEMO = "demo"

        fun intent(context: Context, key: String = Scene.Home.key): Intent =
            Intent(context, AgentDemoActivity::class.java).putExtra(EXTRA_DEMO, key)
    }
}

@Composable
private fun DemoRoot(direct: Scene?, onFinish: () -> Unit) {
    var scene by remember { mutableStateOf(direct) }
    val s = scene
    if (s == null) {
        SceneIndex(onPick = { scene = it }, onClose = onFinish)
    } else {
        key(s) {
            val st = remember(s) { AgentState(s) }
            AgentHome(st, onExit = { if (direct != null) onFinish() else scene = null })
        }
    }
}

/** The review index: each screen of the design can be opened on its own. */
@Composable
private fun SceneIndex(onPick: (Scene) -> Unit, onClose: () -> Unit) {
    val top = WindowInsets.statusBars.asPaddingValues().calculateTopPadding()
    val bottom = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
    BackHandler(onBack = onClose)
    Box(Modifier.fillMaxSize().background(Ag.Bg)) {
        AgSky(0f)
        Column(
            Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(start = 16.dp, end = 16.dp, top = top + 18.dp, bottom = bottom + 24.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Row(horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically) {
                AgOrb(48.dp)
                Column {
                    AgText("Sid Agent", size = 26f, weight = 790, ls = -.03f, lh = 1.2f)
                    AgText("Design demo · sample data, nothing is connected", size = 13f, color = Ag.Muted, lh = 1.4f)
                }
            }
            Scene.entries.groupBy { it.group }.forEach { (group, list) ->
                AgText(group, size = 12.5f, weight = 700, color = Ag.Muted, ls = .06f, lh = 1.3f, modifier = Modifier.padding(start = 4.dp, top = 10.dp))
                list.forEach { s ->
                    Row(
                        Modifier.fillMaxWidth().agCard(18.dp).tap(scale = .98f) { onPick(s) }.padding(horizontal = 14.dp, vertical = 12.dp),
                        horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(Modifier.weight(1f)) {
                            AgText(s.label, size = 15f, weight = 650, lh = 1.35f)
                            AgText("demo=${s.key}", size = 11.5f, color = Ag.Muted, lh = 1.3f)
                        }
                        AgIcon("chev", size = 16.dp, tint = Ag.Muted)
                    }
                }
            }
        }
    }
}
