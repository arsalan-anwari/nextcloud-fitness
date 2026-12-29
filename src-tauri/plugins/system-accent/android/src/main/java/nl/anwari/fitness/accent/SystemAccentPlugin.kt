package nl.anwari.fitness.accent

import android.app.Activity
import android.os.Build
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin

@TauriPlugin
class SystemAccentPlugin(activity: Activity) : Plugin(activity) {
    // A wallpaper change recreates the activity but not the plugin.
    private val context = activity.applicationContext

    @Command
    fun palette(invoke: Invoke) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) {
            invoke.resolve()
            return
        }
        fun hex(id: Int) = String.format("#%06x", context.getColor(id) and 0xffffff)
        invoke.resolve(
            JSObject()
                .put("accent1_0", hex(android.R.color.system_accent1_0))
                .put("accent1_200", hex(android.R.color.system_accent1_200))
                .put("accent1_600", hex(android.R.color.system_accent1_600))
                .put("accent1_800", hex(android.R.color.system_accent1_800))
        )
    }
}
