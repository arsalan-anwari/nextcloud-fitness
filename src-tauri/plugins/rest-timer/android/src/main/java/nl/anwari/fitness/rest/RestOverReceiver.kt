package nl.anwari.fitness.rest

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.media.AudioAttributes
import android.media.AudioManager
import android.media.Ringtone
import android.media.RingtoneManager
import android.net.Uri
import android.os.Build
import android.os.Vibrator

internal const val NOTIFICATION_ID = 1
internal const val EXTRA_SOUND = "sound"
internal const val EXTRA_VIBRATION = "vibration"

private const val CHANNEL_SOUND = "rest-over"
private const val CHANNEL_SILENT = "rest-over-silent"

@Suppress("DEPRECATION")
class RestOverReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val notifications = context.getSystemService(NotificationManager::class.java)
        val audible = intent.getBooleanExtra(EXTRA_SOUND, true) &&
            context.getSystemService(AudioManager::class.java).ringerMode == AudioManager.RINGER_MODE_NORMAL &&
            notifications.currentInterruptionFilter == NotificationManager.INTERRUPTION_FILTER_ALL

        if (intent.getBooleanExtra(EXTRA_VIBRATION, true)) {
            // Android drops notification vibrations in silent mode and battery saver, but not alarm ones.
            context.getSystemService(Vibrator::class.java)
                .vibrate(longArrayOf(0, 400, 200, 400), -1, audio(AudioAttributes.USAGE_ALARM))
        }

        // By name, because the channel keeps this address and an app update can change the number.
        val soundName = context.resources.getResourceEntryName(R.raw.rest_over)
        val sound = Uri.parse("android.resource://${context.packageName}/raw/$soundName")
        notifications.notify(NOTIFICATION_ID, notification(context, notifications, sound, audible))

        // The system plays the channel sound, because Android 17 mutes apps in the background.
        val channelPlays = Build.VERSION.SDK_INT >= Build.VERSION_CODES.O && notifications.areNotificationsEnabled()
        if (audible && !channelPlays) {
            ringtone = RingtoneManager.getRingtone(context, sound)?.apply {
                audioAttributes = audio(AudioAttributes.USAGE_NOTIFICATION)
                play()
            }
        }
    }

    private fun notification(
        context: Context,
        notifications: NotificationManager,
        sound: Uri,
        audible: Boolean
    ): Notification {
        val builder = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val channel = if (audible) {
                NotificationChannel(CHANNEL_SOUND, "Rest is over", NotificationManager.IMPORTANCE_DEFAULT)
                    .apply { setSound(sound, audio(AudioAttributes.USAGE_NOTIFICATION)) }
            } else {
                NotificationChannel(CHANNEL_SILENT, "Rest is over, no sound", NotificationManager.IMPORTANCE_LOW)
            }
            notifications.createNotificationChannel(channel)
            Notification.Builder(context, channel.id)
        } else {
            Notification.Builder(context)
        }
        val openApp = PendingIntent.getActivity(
            context,
            0,
            context.packageManager.getLaunchIntentForPackage(context.packageName),
            PendingIntent.FLAG_IMMUTABLE
        )
        return builder
            .setSmallIcon(android.R.drawable.ic_lock_idle_alarm)
            .setContentTitle("Rest is over")
            // Other categories get a lower volume on Android 15 and newer when they repeat within a minute.
            .setCategory(Notification.CATEGORY_ALARM)
            .setContentIntent(openApp)
            .setAutoCancel(true)
            .build()
    }

    private fun audio(usage: Int) = AudioAttributes.Builder()
        .setUsage(usage)
        .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
        .build()

    private companion object {
        // Without a reference the ringtone can be collected before it has finished.
        var ringtone: Ringtone? = null
    }
}
