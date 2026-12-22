package local.phoenix.discord.wear;

import android.app.Activity;
import android.content.Intent;
import android.content.SharedPreferences;
import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.net.Uri;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.text.InputType;
import android.view.Gravity;
import android.view.InputDevice;
import android.view.MotionEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowManager;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import java.io.BufferedReader;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.net.URLEncoder;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import org.json.JSONArray;
import org.json.JSONObject;

public class MainActivity extends Activity {
    private static final String PREFS = "phoenix_wear";
    private static final String DISCORD_STATUS_API = "https://discordstatus.com/api/v2/status.json";
    private static final String[] QUICK_REPLIES = { "On my way", "Yes", "No", "In a bit", "Call me", "👍" };

    private final Handler handler = new Handler(Looper.getMainLooper());
    private FrameLayout root;
    private ScrollView currentScroll;

    private String screen = "chats"; // "chats" | "thread" | "pair"
    private String bridgeHost = "";
    private String bridgePin = "";
    private String activeThreadId = "";
    private String activeThreadTitle = "";
    private boolean activeCanReply = false;
    private String liveStatusText = "Checking…";
    private int liveStatusColor = Color.parseColor("#2A2E52");

    private final Runnable pollTask = new Runnable() {
        @Override
        public void run() {
            if ("chats".equals(screen) && isPaired()) {
                loadChats(false);
            } else if ("thread".equals(screen) && isPaired()) {
                loadMessages(activeThreadId, false);
            }
            handler.postDelayed(this, 3500);
        }
    };

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        getWindow().getDecorView().setBackgroundColor(Color.parseColor("#0A0A0F"));

        SharedPreferences sp = getSharedPreferences(PREFS, MODE_PRIVATE);
        bridgeHost = sp.getString("host", "");
        bridgePin = sp.getString("pin", "");

        root = new FrameLayout(this);
        GradientDrawable bg = new GradientDrawable(
            GradientDrawable.Orientation.TL_BR,
            new int[] { Color.parseColor("#16183A"), Color.parseColor("#0A0A0F"), Color.parseColor("#260E1C") }
        );
        root.setBackground(bg);
        setContentView(root);

        fetchDiscordStatus();
        if (isPaired()) {
            showChatsScreen();
        } else {
            showPairScreen(null);
        }
    }

    private boolean isPaired() {
        return bridgeHost != null && !bridgeHost.trim().isEmpty()
            && bridgePin != null && bridgePin.trim().length() == 6;
    }

    private void savePairing(String host, String pin) {
        String clean = host.trim().replace("http://", "").replace("https://", "");
        while (clean.endsWith("/")) clean = clean.substring(0, clean.length() - 1);
        if (!clean.contains(":")) clean = clean + ":8765";
        bridgeHost = clean;
        bridgePin = pin.trim();
        getSharedPreferences(PREFS, MODE_PRIVATE)
            .edit()
            .putString("host", bridgeHost)
            .putString("pin", bridgePin)
            .apply();
    }

    private void showPairScreen(String errorMsg) {
        screen = "pair";
        root.removeAllViews();
        currentScroll = makeScroll();
        LinearLayout col = makeCol(22, 14, 22, 26);

        ImageView logo = new ImageView(this);
        logo.setImageResource(R.mipmap.ic_launcher);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(dp(36), dp(36));
        lp.bottomMargin = dp(4);
        col.addView(logo, lp);

        TextView t = label("Phoenix Chat", 13.5f, Color.WHITE, true);
        col.addView(t);

        TextView statusPill = makePill(liveStatusText, liveStatusColor, 9f, v -> fetchDiscordStatus());
        LinearLayout.LayoutParams spLp = wrapLp();
        spLp.topMargin = dp(3);
        spLp.bottomMargin = dp(6);
        col.addView(statusPill, spLp);

        if (errorMsg != null && !errorMsg.isEmpty()) {
            TextView err = label(errorMsg, 9.5f, Color.parseColor("#FF7A99"), false);
            err.setPadding(0, 0, 0, dp(4));
            col.addView(err);
        }

        EditText hostIn = makeInput("Phone IP:8765", bridgeHost.isEmpty() ? "192.168.0." : bridgeHost, InputType.TYPE_CLASS_TEXT);
        col.addView(hostIn, matchLp(0, 4));

        EditText pinIn = makeInput("6-digit PIN", bridgePin, InputType.TYPE_CLASS_NUMBER);
        col.addView(pinIn, matchLp(4, 6));

        TextView connectBtn = makeButton("Connect Phone", Color.parseColor("#5865F2"), v -> {
            String h = hostIn.getText().toString().trim();
            String p = pinIn.getText().toString().trim();
            if (h.isEmpty() || p.length() != 6) {
                showPairScreen("Enter IP:8765 & 6-digit PIN");
                return;
            }
            savePairing(h, p);
            testBridgeAndOpen();
        });
        col.addView(connectBtn, matchLp(2, 6));

        TextView hint = label("Open Phoenix Bridge on your Android\nphone to get IP & 6-digit PIN", 8.5f, Color.parseColor("#98A0B8"), false);
        hint.setPadding(0, dp(4), 0, 0);
        col.addView(hint);

        currentScroll.addView(col);
        root.addView(currentScroll);
    }

    private void testBridgeAndOpen() {
        new Thread(() -> {
            String res = httpGet("http://" + bridgeHost + "/status?pin=" + enc(bridgePin));
            handler.post(() -> {
                if (res != null && res.contains("\"ok\":true")) {
                    showChatsScreen();
                } else {
                    showPairScreen("Could not reach phone bridge");
                }
            });
        }).start();
    }

    private void showChatsScreen() {
        screen = "chats";
        root.removeAllViews();
        currentScroll = makeScroll();
        LinearLayout col = makeCol(18, 14, 18, 28);

        // Header bar
        LinearLayout hdr = new LinearLayout(this);
        hdr.setOrientation(LinearLayout.HORIZONTAL);
        hdr.setGravity(Gravity.CENTER);
        ImageView mini = new ImageView(this);
        mini.setImageResource(R.mipmap.ic_launcher);
        LinearLayout.LayoutParams ml = new LinearLayout.LayoutParams(dp(20), dp(20));
        ml.rightMargin = dp(6);
        hdr.addView(mini, ml);
        hdr.addView(label("Discord Chats", 13f, Color.WHITE, true));
        col.addView(hdr, matchLp(0, 4));

        LinearLayout chips = new LinearLayout(this);
        chips.setOrientation(LinearLayout.HORIZONTAL);
        chips.setGravity(Gravity.CENTER);
        chips.addView(makePill(liveStatusText, liveStatusColor, 8.5f, v -> fetchDiscordStatus()));
        View spacer = new View(this);
        chips.addView(spacer, new LinearLayout.LayoutParams(dp(5), dp(1)));
        chips.addView(makePill("Pair", Color.parseColor("#25283C"), 8.5f, v -> showPairScreen(null)));
        col.addView(chips, matchLp(2, 8));

        LinearLayout listBox = new LinearLayout(this);
        listBox.setOrientation(LinearLayout.VERTICAL);
        listBox.setTag("chats_list");
        listBox.addView(label("Syncing with phone…", 10f, Color.parseColor("#98A0B8"), false));
        col.addView(listBox, matchLp(0, 6));

        currentScroll.addView(col);
        root.addView(currentScroll);
        loadChats(true);
    }

    private void loadChats(boolean showEmpty) {
        new Thread(() -> {
            String raw = httpGet("http://" + bridgeHost + "/chats?pin=" + enc(bridgePin));
            List<JSONObject> items = new ArrayList<>();
            boolean ok = false;
            if (raw != null) {
                try {
                    JSONArray arr = new JSONArray(raw);
                    ok = true;
                    for (int i = 0; i < arr.length(); i++) {
                        items.add(arr.getJSONObject(i));
                    }
                } catch (Throwable ignored) {}
            }
            final boolean fOk = ok;
            handler.post(() -> {
                if (!"chats".equals(screen)) return;
                LinearLayout listBox = root.findViewWithTag("chats_list");
                if (listBox == null) return;
                listBox.removeAllViews();
                if (!fOk) {
                    listBox.addView(label("Phone unreachable.\nCheck Wi-Fi & Phoenix Bridge.", 9.5f, Color.parseColor("#FF85A1"), false));
                    return;
                }
                if (items.isEmpty()) {
                    listBox.addView(label("No Discord notifications yet.\nNew DMs & mentions appear here.", 9.5f, Color.parseColor("#98A0B8"), false));
                    return;
                }
                for (JSONObject o : items) {
                    String id = o.optString("id");
                    String title = o.optString("title", "Discord");
                    String last = o.optString("lastText", "");
                    int unread = o.optInt("unread", 0);
                    boolean canReply = o.optBoolean("canReply", false);
                    listBox.addView(makeChatCard(title, last, unread, v -> {
                        activeThreadId = id;
                        activeThreadTitle = title;
                        activeCanReply = canReply;
                        showThreadScreen();
                    }), matchLp(0, 6));
                }
            });
        }).start();
    }

    private View makeChatCard(String title, String last, int unread, View.OnClickListener click) {
        LinearLayout card = new LinearLayout(this);
        card.setOrientation(LinearLayout.VERTICAL);
        card.setPadding(dp(11), dp(8), dp(11), dp(8));
        GradientDrawable d = new GradientDrawable();
        d.setColor(unread > 0 ? Color.parseColor("#242952") : Color.parseColor("#181A28"));
        d.setCornerRadius(dp(14));
        d.setStroke(dp(1), unread > 0 ? Color.parseColor("#705865F2") : Color.parseColor("#24FFFFFF"));
        card.setBackground(d);
        card.setOnClickListener(click);

        TextView t = new TextView(this);
        t.setText((unread > 0 ? "● " : "") + title);
        t.setTextColor(Color.WHITE);
        t.setTextSize(11f);
        t.setTypeface(Typeface.DEFAULT_BOLD);
        t.setMaxLines(1);
        card.addView(t);

        TextView m = new TextView(this);
        m.setText(last.isEmpty() ? "(attachment / empty)" : last);
        m.setTextColor(Color.parseColor("#AEB6CE"));
        m.setTextSize(9.5f);
        m.setMaxLines(2);
        card.addView(m);
        return card;
    }

    private void showThreadScreen() {
        screen = "thread";
        root.removeAllViews();
        currentScroll = makeScroll();
        LinearLayout col = makeCol(16, 12, 16, 30);

        // Top nav
        LinearLayout top = new LinearLayout(this);
        top.setOrientation(LinearLayout.HORIZONTAL);
        top.setGravity(Gravity.CENTER_VERTICAL);
        top.addView(makePill("‹", Color.parseColor("#25283C"), 12f, v -> showChatsScreen()));
        TextView name = label(activeThreadTitle, 11.5f, Color.WHITE, true);
        name.setMaxLines(1);
        LinearLayout.LayoutParams nl = new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f);
        nl.leftMargin = dp(6);
        top.addView(name, nl);
        col.addView(top, matchLp(0, 6));

        LinearLayout msgBox = new LinearLayout(this);
        msgBox.setOrientation(LinearLayout.VERTICAL);
        msgBox.setTag("msg_box");
        msgBox.addView(label("Loading messages…", 9.5f, Color.parseColor("#98A0B8"), false));
        col.addView(msgBox, matchLp(0, 8));

        if (activeCanReply) {
            // Reply box (Gboard / Samsung voice dictation!)
            EditText replyIn = makeInput("Reply or dictate…", "", InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_CAP_SENTENCES);
            col.addView(replyIn, matchLp(0, 5));

            col.addView(makeButton("Send Reply", Color.parseColor("#5865F2"), v -> {
                String txt = replyIn.getText().toString().trim();
                if (!txt.isEmpty()) {
                    replyIn.setText("");
                    sendReply(txt);
                }
            }), matchLp(0, 8));

            // WhatsApp-style 1-tap quick reply chips (2 columns)
            LinearLayout row = null;
            for (int i = 0; i < QUICK_REPLIES.length; i++) {
                if (i % 2 == 0) {
                    row = new LinearLayout(this);
                    row.setOrientation(LinearLayout.HORIZONTAL);
                    row.setGravity(Gravity.CENTER);
                    col.addView(row, matchLp(0, 4));
                }
                final String q = QUICK_REPLIES[i];
                TextView chip = makePill(q, Color.parseColor("#24273A"), 9f, v -> sendReply(q));
                LinearLayout.LayoutParams cl = new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f);
                if (i % 2 == 0) cl.rightMargin = dp(3);
                row.addView(chip, cl);
            }
        } else {
            col.addView(label("Read-only notification\n(no reply action provided by Discord)", 9f, Color.parseColor("#98A0B8"), false));
        }

        currentScroll.addView(col);
        root.addView(currentScroll);
        loadMessages(activeThreadId, true);
    }

    private void loadMessages(String id, boolean scrollBottom) {
        new Thread(() -> {
            String raw = httpGet("http://" + bridgeHost + "/messages?pin=" + enc(bridgePin) + "&id=" + enc(id));
            List<JSONObject> msgs = new ArrayList<>();
            if (raw != null) {
                try {
                    JSONArray arr = new JSONArray(raw);
                    for (int i = 0; i < arr.length(); i++) msgs.add(arr.getJSONObject(i));
                } catch (Throwable ignored) {}
            }
            handler.post(() -> {
                if (!"thread".equals(screen) || !id.equals(activeThreadId)) return;
                LinearLayout msgBox = root.findViewWithTag("msg_box");
                if (msgBox == null) return;
                msgBox.removeAllViews();
                if (msgs.isEmpty()) {
                    msgBox.addView(label("No messages in this thread.", 9.5f, Color.parseColor("#98A0B8"), false));
                    return;
                }
                for (JSONObject m : msgs) {
                    boolean fromMe = m.optBoolean("fromMe", false);
                    String sender = m.optString("sender", "");
                    String text = m.optString("text", "");
                    msgBox.addView(makeBubble(sender, text, fromMe), matchLp(0, 5));
                }
                if (scrollBottom && currentScroll != null) {
                    currentScroll.post(() -> currentScroll.fullScroll(View.FOCUS_DOWN));
                }
            });
        }).start();
    }

    private View makeBubble(String sender, String text, boolean fromMe) {
        LinearLayout wrap = new LinearLayout(this);
        wrap.setOrientation(LinearLayout.VERTICAL);
        wrap.setGravity(fromMe ? Gravity.END : Gravity.START);

        LinearLayout b = new LinearLayout(this);
        b.setOrientation(LinearLayout.VERTICAL);
        b.setPadding(dp(9), dp(5), dp(9), dp(5));
        GradientDrawable d = new GradientDrawable();
        d.setColor(fromMe ? Color.parseColor("#5865F2") : Color.parseColor("#1D2033"));
        d.setCornerRadius(dp(12));
        b.setBackground(d);

        if (!fromMe && !sender.isEmpty() && !sender.equals(activeThreadTitle)) {
            TextView s = new TextView(this);
            s.setText(sender);
            s.setTextColor(Color.parseColor("#94A3FF"));
            s.setTextSize(8.2f);
            s.setTypeface(Typeface.DEFAULT_BOLD);
            b.addView(s);
        }
        TextView t = new TextView(this);
        t.setText(text);
        t.setTextColor(Color.WHITE);
        t.setTextSize(10f);
        b.addView(t);

        wrap.addView(b, new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT
        ));
        return wrap;
    }

    private void sendReply(String text) {
        new Thread(() -> {
            boolean ok = httpPost(
                "http://" + bridgeHost + "/reply?pin=" + enc(bridgePin) + "&id=" + enc(activeThreadId),
                text
            );
            handler.post(() -> {
                if (ok) loadMessages(activeThreadId, true);
            });
        }).start();
    }

    private void fetchDiscordStatus() {
        new Thread(() -> {
            String txt = "Offline";
            int color = Color.parseColor("#472631");
            String raw = httpGet(DISCORD_STATUS_API);
            if (raw != null && raw.toLowerCase().contains("operational")) {
                txt = "● Online";
                color = Color.parseColor("#13402F");
            } else if (raw != null) {
                txt = "▲ Degraded";
                color = Color.parseColor("#4A3516");
            }
            final String ft = txt;
            final int fc = color;
            handler.post(() -> {
                liveStatusText = ft;
                liveStatusColor = fc;
            });
        }).start();
    }

    private HttpURLConnection openConnectionPreferWifi(String urlStr) throws Exception {
        URL url = new URL(urlStr);
        String host = url.getHost() == null ? "" : url.getHost();
        boolean isLan = host.startsWith("192.168.") || host.startsWith("10.") || host.startsWith("172.");
        if (isLan) {
            try {
                android.net.ConnectivityManager cm = (android.net.ConnectivityManager) getSystemService(CONNECTIVITY_SERVICE);
                if (cm != null) {
                    for (android.net.Network net : cm.getAllNetworks()) {
                        android.net.NetworkCapabilities caps = cm.getNetworkCapabilities(net);
                        if (caps != null && caps.hasTransport(android.net.NetworkCapabilities.TRANSPORT_WIFI)) {
                            return (HttpURLConnection) net.openConnection(url);
                        }
                    }
                }
            } catch (Throwable ignored) {}
        }
        return (HttpURLConnection) url.openConnection();
    }

    private String httpGet(String urlStr) {
        HttpURLConnection conn = null;
        try {
            conn = openConnectionPreferWifi(urlStr);
            conn.setConnectTimeout(5000);
            conn.setReadTimeout(5000);
            conn.setRequestMethod("GET");
            if (conn.getResponseCode() != 200) return null;
            return readAll(conn.getInputStream());
        } catch (Throwable ignored) {
            return null;
        } finally {
            if (conn != null) conn.disconnect();
        }
    }

    private boolean httpPost(String urlStr, String body) {
        HttpURLConnection conn = null;
        try {
            byte[] bytes = body.getBytes(StandardCharsets.UTF_8);
            conn = openConnectionPreferWifi(urlStr);
            conn.setConnectTimeout(5000);
            conn.setReadTimeout(5000);
            conn.setRequestMethod("POST");
            conn.setDoOutput(true);
            conn.setRequestProperty("Content-Type", "text/plain; charset=utf-8");
            conn.setFixedLengthStreamingMode(bytes.length);
            OutputStream out = conn.getOutputStream();
            out.write(bytes);
            out.flush();
            return conn.getResponseCode() == 200;
        } catch (Throwable ignored) {
            return false;
        } finally {
            if (conn != null) conn.disconnect();
        }
    }

    private String readAll(InputStream in) throws Exception {
        BufferedReader br = new BufferedReader(new InputStreamReader(in, StandardCharsets.UTF_8));
        StringBuilder sb = new StringBuilder();
        String line;
        while ((line = br.readLine()) != null) sb.append(line);
        br.close();
        return sb.toString();
    }

    private String enc(String s) {
        try { return URLEncoder.encode(s == null ? "" : s, "UTF-8"); } catch (Exception e) { return ""; }
    }

    private ScrollView makeScroll() {
        ScrollView sv = new ScrollView(this);
        sv.setFillViewport(true);
        sv.setVerticalScrollBarEnabled(false);
        return sv;
    }

    private LinearLayout makeCol(int l, int t, int r, int b) {
        LinearLayout col = new LinearLayout(this);
        col.setOrientation(LinearLayout.VERTICAL);
        col.setGravity(Gravity.CENTER_HORIZONTAL);
        col.setPadding(dp(l), dp(t), dp(r), dp(b));
        return col;
    }

    private TextView label(String text, float sp, int color, boolean bold) {
        TextView tv = new TextView(this);
        tv.setText(text);
        tv.setTextColor(color);
        tv.setTextSize(sp);
        if (bold) tv.setTypeface(Typeface.DEFAULT_BOLD);
        tv.setGravity(Gravity.CENTER);
        return tv;
    }

    private TextView makePill(String text, int bgColor, float sp, View.OnClickListener click) {
        TextView tv = new TextView(this);
        tv.setText(text);
        tv.setTextColor(Color.WHITE);
        tv.setTextSize(sp);
        tv.setTypeface(Typeface.DEFAULT_BOLD);
        tv.setGravity(Gravity.CENTER);
        tv.setPadding(dp(9), dp(4), dp(9), dp(4));
        GradientDrawable d = new GradientDrawable();
        d.setColor(bgColor);
        d.setCornerRadius(dp(999));
        d.setStroke(dp(1), Color.parseColor("#35FFFFFF"));
        tv.setBackground(d);
        tv.setOnClickListener(click);
        return tv;
    }

    private TextView makeButton(String text, int bgColor, View.OnClickListener click) {
        TextView b = new TextView(this);
        b.setText(text);
        b.setTextColor(Color.WHITE);
        b.setTextSize(10.5f);
        b.setTypeface(Typeface.DEFAULT_BOLD);
        b.setGravity(Gravity.CENTER);
        b.setPadding(dp(10), dp(7), dp(10), dp(7));
        GradientDrawable d = new GradientDrawable();
        d.setColor(bgColor);
        d.setCornerRadius(dp(999));
        b.setBackground(d);
        b.setOnClickListener(click);
        return b;
    }

    private EditText makeInput(String hint, String value, int inputType) {
        EditText et = new EditText(this);
        et.setHint(hint);
        et.setHintTextColor(Color.parseColor("#6E7690"));
        et.setText(value);
        et.setTextColor(Color.WHITE);
        et.setTextSize(10f);
        et.setSingleLine(true);
        et.setGravity(Gravity.CENTER);
        et.setInputType(inputType);
        et.setPadding(dp(10), dp(5), dp(10), dp(5));
        GradientDrawable d = new GradientDrawable();
        d.setColor(Color.parseColor("#181A2B"));
        d.setCornerRadius(dp(999));
        d.setStroke(dp(1), Color.parseColor("#38FFFFFF"));
        et.setBackground(d);
        return et;
    }

    private LinearLayout.LayoutParams wrapLp() {
        return new LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
    }

    private LinearLayout.LayoutParams matchLp(int topDp, int bottomDp) {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT
        );
        lp.topMargin = dp(topDp);
        lp.bottomMargin = dp(bottomDp);
        return lp;
    }

    // Rotating bezel / crown scroll support
    @Override
    public boolean onGenericMotionEvent(MotionEvent event) {
        if (event.getAction() == MotionEvent.ACTION_SCROLL
            && event.isFromSource(InputDevice.SOURCE_ROTARY_ENCODER)
            && currentScroll != null) {
            float delta = -event.getAxisValue(MotionEvent.AXIS_SCROLL);
            currentScroll.scrollBy(0, Math.round(delta * dp(64)));
            return true;
        }
        return super.onGenericMotionEvent(event);
    }

    @Override
    public void onBackPressed() {
        if ("thread".equals(screen)) {
            showChatsScreen();
        } else {
            super.onBackPressed();
        }
    }

    @Override
    protected void onResume() {
        super.onResume();
        handler.post(pollTask);
    }

    @Override
    protected void onPause() {
        handler.removeCallbacks(pollTask);
        super.onPause();
    }

    private int dp(int v) {
        return Math.round(v * getResources().getDisplayMetrics().density);
    }
}
