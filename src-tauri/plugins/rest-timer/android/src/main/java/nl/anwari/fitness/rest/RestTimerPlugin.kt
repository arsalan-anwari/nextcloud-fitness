package nl.anwari.fitness.rest

import android.Manifest
import android.app.Activity
import android.app.AlarmManager
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Intent
import android.os.Build
import android.os.Handler
import android.os.Looper
import app.tauri.PermissionState
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.Permission
import app.tauri.annotation.PermissionCallback
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.Plugin

@InvokeArg
class StartArgs {
    var endsAt: Long = 0
    var sound: Boolean = true
    var vibration: Boolean = true
}

@TauriPlugin(
    permissions = [
        Permission(strings = [Manifest.permission.POST_NOTIFICATIONS], alias = "notifications")
    ]
)
class RestTimerPlugin(activity: Activity) : Plugin(activity) {
    private val context = activity.applicationContext
    private val alarms = context.getSystemService(AlarmManager::class.java)
    private val notifications = context.getSystemService(NotificationManager::class.java)
    private val handler = Handler(Looper.getMainLooper())

    @Command
    fun start(invoke: Invoke) {
        val args = invoke.parseArgs(StartArgs::class.java)
        clear()
        val restOver = restOverIntent()
            .putExtra(EXTRA_SOUND, args.sound)
            .putExtra(EXTRA_VIBRATION, args.vibration)
        val left = args.endsAt - System.currentTimeMillis()
        if (left < MIN_ALARM_DELAY_MS) {
            handler.postDelayed({ context.sendBroadcast(restOver) }, left)
        } else if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S || alarms.canScheduleExactAlarms()) {
            alarms.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, args.endsAt, pending(restOver))
        } else {
            alarms.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, args.endsAt, pending(restOver))
        }

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
            getPermissionState("notifications") == PermissionState.PROMPT
        ) {
            requestPermissionForAlias("notifications", invoke, "permissionAnswered")
        } else {
            invoke.resolve()
        }
    }

    @PermissionCallback
    fun permissionAnswered(invoke: Invoke) = invoke.resolve()

    @Command
    fun stop(invoke: Invoke) {
        clear()
        invoke.resolve()
    }

    // The variant with a parameter needs the appcompat library.
    @Suppress("OVERRIDE_DEPRECATION")
    override fun onResume() = notifications.cancel(NOTIFICATION_ID)

    private fun clear() {
        handler.removeCallbacksAndMessages(null)
        alarms.cancel(pending(restOverIntent()))
        notifications.cancel(NOTIFICATION_ID)
    }

    private fun restOverIntent() =
        Intent(context, RestOverReceiver::class.java).addFlags(Intent.FLAG_RECEIVER_FOREGROUND)

    private fun pending(intent: Intent) = PendingIntent.getBroadcast(
        context,
        0,
        intent,
        PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
    )

    private companion object {
        // Android delays an alarm that is set less than 5 seconds ahead.
        const val MIN_ALARM_DELAY_MS = 5000
    }
}
