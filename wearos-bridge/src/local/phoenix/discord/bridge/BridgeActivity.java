package local.phoenix.discord.bridge;

import android.app.Activity;
import android.content.Intent;
import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.provider.Settings;
import android.view.Gravity;
import android.view.ViewGroup;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import java.net.Inet4Address;
import java.net.InetAddress;
import java.net.NetworkInterface;
import java.util.Enumeration;

public class BridgeActivity extends Activity {
    private TextView statusText;
    private TextView endpointText;
    private TextView pinText;
    private TextView countText;
    private final Handler handler = new Handler(Looper.getMainLooper());
    private final Runnable ticker = new Runnable() {
        @Override
        public void run() {
            refreshUi();
            handler.postDelayed(this, 1500);
        }
    };

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);

        ScrollView scroll = new ScrollView(this);
        GradientDrawable bg = new GradientDrawable(
            GradientDrawable.Orientation.TL_BR,
            new int[] { Color.parseColor("#141736"), Color.parseColor("#0A0A0F"), Color.parseColor("#260E1B") }
        );
        scroll.setBackground(bg);

        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setGravity(Gravity.CENTER_HORIZONTAL);
        root.setPadding(dp(24), dp(48), dp(24), dp(36));

        ImageView logo = new ImageView(this);
        logo.setImageResource(R.mipmap.ic_launcher);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(dp(72), dp(72));
        lp.bottomMargin = dp(12);
        root.addView(logo, lp);

        TextView title = new TextView(this);
        title.setText("Phoenix Bridge");
        title.setTextColor(Color.WHITE);
        title.setTextSize(24f);
        title.setTypeface(Typeface.DEFAULT_BOLD);
        root.addView(title);

        TextView sub = new TextView(this);
        sub.setText("Private Wi-Fi notification-reply relay for Galaxy Watch");
        sub.setTextColor(Color.parseColor("#98A0B8"));
        sub.setTextSize(13f);
        sub.setGravity(Gravity.CENTER);
        LinearLayout.LayoutParams subLp = new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT
        );
        subLp.topMargin = dp(4);
        subLp.bottomMargin = dp(20);
        root.addView(sub, subLp);

        LinearLayout card = new LinearLayout(this);
        card.setOrientation(LinearLayout.VERTICAL);
        card.setPadding(dp(18), dp(18), dp(18), dp(18));
        GradientDrawable cardBg = new GradientDrawable();
        cardBg.setColor(Color.parseColor("#CC161826"));
        cardBg.setCornerRadius(dp(16));
        cardBg.setStroke(dp(1), Color.parseColor("#22FFFFFF"));
        card.setBackground(cardBg);

        statusText = makeRow(card, "Status", 14f, Color.WHITE);
        endpointText = makeRow(card, "Watch Address", 18f, Color.parseColor("#8FA0FF"));
        pinText = makeRow(card, "Pairing PIN", 26f, Color.parseColor("#FF5C8A"));
        countText = makeRow(card, "Captured Discord Chats", 15f, Color.parseColor("#23D18B"));

        LinearLayout.LayoutParams cLp = new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT
        );
        cLp.bottomMargin = dp(18);
        root.addView(card, cLp);

        TextView permBtn = makeBtn("Enable Notification Access", Color.parseColor("#5865F2"));
        permBtn.setOnClickListener(v -> startActivity(new Intent(Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS)));
        root.addView(permBtn);

        TextView note = new TextView(this);
        note.setText("Enter the Watch Address and 6-digit PIN inside Phoenix Discord on your Galaxy Watch 8.\n\n100% local LAN — zero user tokens, zero cloud servers. Keep Discord notifications enabled on this phone.");
        note.setTextColor(Color.parseColor("#98A0B8"));
        note.setTextSize(12.5f);
        note.setGravity(Gravity.CENTER);
        note.setLineSpacing(dp(3), 1.0f);
        LinearLayout.LayoutParams nLp = new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT
        );
        nLp.topMargin = dp(18);
        root.addView(note, nLp);

        scroll.addView(root);
        setContentView(scroll);
        refreshUi();
    }

    private TextView makeRow(LinearLayout parent, String label, float valueSp, int color) {
        TextView l = new TextView(this);
        l.setText(label);
        l.setTextColor(Color.parseColor("#98A0B8"));
        l.setTextSize(11.5f);
        LinearLayout.LayoutParams lLp = new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT
        );
        lLp.topMargin = dp(8);
        parent.addView(l, lLp);

        TextView v = new TextView(this);
        v.setTextColor(color);
        v.setTextSize(valueSp);
        v.setTypeface(Typeface.DEFAULT_BOLD);
        parent.addView(v);
        return v;
    }

    private TextView makeBtn(String label, int color) {
        TextView b = new TextView(this);
        b.setText(label);
        b.setTextColor(Color.WHITE);
        b.setTextSize(15f);
        b.setTypeface(Typeface.DEFAULT_BOLD);
        b.setGravity(Gravity.CENTER);
        b.setPadding(dp(16), dp(14), dp(16), dp(14));
        GradientDrawable d = new GradientDrawable();
        d.setColor(color);
        d.setCornerRadius(dp(999));
        b.setBackground(d);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT
        );
        b.setLayoutParams(lp);
        return b;
    }

    private void refreshUi() {
        boolean on = DiscordNotificationService.serviceConnected && DiscordNotificationService.serverRunning;
        statusText.setText(on ? "● Running on local Wi-Fi" : "○ Waiting for Notification Access");
        statusText.setTextColor(on ? Color.parseColor("#23D18B") : Color.parseColor("#F59E0B"));
        endpointText.setText(getLocalIp() + ":" + DiscordNotificationService.PORT);
        pinText.setText(DiscordNotificationService.pairingPin);
        countText.setText(String.valueOf(DiscordNotificationService.THREADS.size()));
    }

    private String getLocalIp() {
        try {
            Enumeration<NetworkInterface> nis = NetworkInterface.getNetworkInterfaces();
            while (nis.hasMoreElements()) {
                NetworkInterface ni = nis.nextElement();
                if (!ni.isUp() || ni.isLoopback()) continue;
                Enumeration<InetAddress> addrs = ni.getInetAddresses();
                while (addrs.hasMoreElements()) {
                    InetAddress a = addrs.nextElement();
                    if (a instanceof Inet4Address && !a.isLoopbackAddress()) {
                        return a.getHostAddress();
                    }
                }
            }
        } catch (Throwable ignored) {}
        return "connect-wifi";
    }

    @Override
    protected void onResume() {
        super.onResume();
        handler.post(ticker);
    }

    @Override
    protected void onPause() {
        handler.removeCallbacks(ticker);
        super.onPause();
    }

    private int dp(int v) {
        return Math.round(v * getResources().getDisplayMetrics().density);
    }
}
