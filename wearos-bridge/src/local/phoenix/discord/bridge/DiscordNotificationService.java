package local.phoenix.discord.bridge;

import android.app.Notification;
import android.app.PendingIntent;
import android.app.RemoteInput;
import android.content.Intent;
import android.os.Bundle;
import android.os.Parcelable;
import android.service.notification.NotificationListenerService;
import android.service.notification.StatusBarNotification;
import java.io.BufferedReader;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.OutputStream;
import java.net.InetSocketAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.net.URLDecoder;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.json.JSONArray;
import org.json.JSONObject;

public class DiscordNotificationService extends NotificationListenerService {
    public static final String DISCORD_PKG = "com.discord";
    public static final int PORT = 8765;

    static class Msg {
        final String sender;
        final String text;
        final long ts;
        final boolean fromMe;
        Msg(String sender, String text, long ts, boolean fromMe) {
            this.sender = sender; this.text = text; this.ts = ts; this.fromMe = fromMe;
        }
    }

    static class ThreadData {
        final String id;
        String title;
        String lastText;
        long lastTs;
        int unread;
        PendingIntent replyIntent;
        RemoteInput[] remoteInputs;
        final List<Msg> messages = new ArrayList<>();
        ThreadData(String id, String title) { this.id = id; this.title = title; }
    }

    public static final Map<String, ThreadData> THREADS =
        Collections.synchronizedMap(new LinkedHashMap<>());
    public static volatile boolean serviceConnected = false;
    public static volatile boolean serverRunning = false;
    public static volatile String pairingPin = "000000";
    private ServerSocket serverSocket;

    @Override
    public void onListenerConnected() {
        super.onListenerConnected();
        serviceConnected = true;
        pairingPin = loadOrCreatePin();
        enterForeground();
        try {
            StatusBarNotification[] active = getActiveNotifications();
            if (active != null) {
                for (StatusBarNotification sbn : active) {
                    ingestNotification(sbn);
                }
            }
        } catch (Throwable ignored) {}
        startHttpServer();
    }

    private void enterForeground() {
        try {
            String chId = "phoenix_bridge_ch";
            android.app.NotificationManager nm = (android.app.NotificationManager) getSystemService(NOTIFICATION_SERVICE);
            if (nm != null && android.os.Build.VERSION.SDK_INT >= 26) {
                android.app.NotificationChannel ch = new android.app.NotificationChannel(
                    chId, "Phoenix Bridge Relay", android.app.NotificationManager.IMPORTANCE_MIN
                );
                ch.setShowBadge(false);
                nm.createNotificationChannel(ch);
            }
            Notification.Builder nb = android.os.Build.VERSION.SDK_INT >= 26
                ? new Notification.Builder(this, chId)
                : new Notification.Builder(this);
            nb.setSmallIcon(R.mipmap.ic_launcher)
              .setContentTitle("Phoenix Bridge running")
              .setContentText("Local Wi-Fi relay on port " + PORT)
              .setOngoing(true);
            if (android.os.Build.VERSION.SDK_INT >= 29) {
                startForeground(4242, nb.build(), android.content.pm.ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC);
            } else {
                startForeground(4242, nb.build());
            }
        } catch (Throwable ignored) {}
    }

    @Override
    public void onListenerDisconnected() {
        serviceConnected = false;
        stopHttpServer();
        super.onListenerDisconnected();
    }

    @Override
    public void onDestroy() {
        stopHttpServer();
        super.onDestroy();
    }

    @Override
    public void onNotificationPosted(StatusBarNotification sbn) {
        ingestNotification(sbn);
    }

    private String loadOrCreatePin() {
        android.content.SharedPreferences sp = getSharedPreferences("phoenix_bridge", MODE_PRIVATE);
        String p = sp.getString("pin", null);
        if (p == null || p.length() != 6) {
            int code = 100000 + new java.security.SecureRandom().nextInt(900000);
            p = String.valueOf(code);
            sp.edit().putString("pin", p).apply();
        }
        return p;
    }

    private void ingestNotification(StatusBarNotification sbn) {
        if (sbn == null || !DISCORD_PKG.equals(sbn.getPackageName())) return;
        Notification n = sbn.getNotification();
        if (n == null || n.extras == null) return;
        if ((n.flags & Notification.FLAG_GROUP_SUMMARY) != 0) return;

        Bundle e = n.extras;
        CharSequence titleCs = e.getCharSequence(Notification.EXTRA_CONVERSATION_TITLE);
        if (titleCs == null) titleCs = e.getCharSequence(Notification.EXTRA_TITLE);
        CharSequence textCs = e.getCharSequence(Notification.EXTRA_TEXT);
        if (titleCs == null && textCs == null) return;

        String title = titleCs == null ? "Discord" : titleCs.toString();
        String text = textCs == null ? "" : textCs.toString();
        String id = sbn.getKey();

        // Extract Reply RemoteInput action (official Discord Android notification reply)
        PendingIntent replyIntent = null;
        RemoteInput[] remoteInputs = null;
        if (n.actions != null) {
            for (Notification.Action act : n.actions) {
                if (act.getRemoteInputs() != null && act.getRemoteInputs().length > 0 && act.actionIntent != null) {
                    replyIntent = act.actionIntent;
                    remoteInputs = act.getRemoteInputs();
                    break;
                }
            }
        }

        synchronized (THREADS) {
            ThreadData td = THREADS.get(id);
            if (td == null) {
                td = new ThreadData(id, title);
                THREADS.put(id, td);
            }
            td.title = title;
            td.lastText = text;
            td.lastTs = sbn.getPostTime();
            td.unread += 1;
            if (replyIntent != null) {
                td.replyIntent = replyIntent;
                td.remoteInputs = remoteInputs;
            }

            // Read MessagingStyle history when Discord includes it
            Parcelable[] msgs = e.getParcelableArray(Notification.EXTRA_MESSAGES);
            if (msgs != null && msgs.length > 0) {
                td.messages.clear();
                for (Parcelable p : msgs) {
                    if (p instanceof Bundle) {
                        Bundle mb = (Bundle) p;
                        CharSequence mt = mb.getCharSequence("text");
                        CharSequence ms = mb.getCharSequence("sender");
                        long mtime = mb.getLong("time", sbn.getPostTime());
                        if (mt != null) {
                            td.messages.add(new Msg(
                                ms == null ? title : ms.toString(),
                                mt.toString(),
                                mtime,
                                false
                            ));
                        }
                    }
                }
                if (!td.messages.isEmpty()) {
                    Msg last = td.messages.get(td.messages.size() - 1);
                    td.lastText = last.text;
                    td.lastTs = last.ts;
                }
            } else if (!text.isEmpty()) {
                td.messages.add(new Msg(title, text, sbn.getPostTime(), false));
                if (td.messages.size() > 30) td.messages.remove(0);
            }

            // Cap stored threads to keep memory tiny
            while (THREADS.size() > 40) {
                String oldest = THREADS.keySet().iterator().next();
                THREADS.remove(oldest);
            }
        }
    }

    private boolean sendReply(String threadId, String replyText) {
        ThreadData td;
        synchronized (THREADS) {
            td = THREADS.get(threadId);
        }
        if (td == null || td.replyIntent == null || td.remoteInputs == null || replyText.trim().isEmpty()) {
            return false;
        }
        try {
            Intent intent = new Intent();
            Bundle results = new Bundle();
            for (RemoteInput ri : td.remoteInputs) {
                results.putCharSequence(ri.getResultKey(), replyText);
            }
            RemoteInput.addResultsToIntent(td.remoteInputs, intent, results);
            td.replyIntent.send(this, 0, intent);
            synchronized (THREADS) {
                td.messages.add(new Msg("You", replyText, System.currentTimeMillis(), true));
                td.lastText = "You: " + replyText;
                td.lastTs = System.currentTimeMillis();
                td.unread = 0;
            }
            return true;
        } catch (Throwable t) {
            return false;
        }
    }

    private void startHttpServer() {
        if (serverRunning) return;
        serverRunning = true;
        new Thread(() -> {
            try {
                serverSocket = new ServerSocket();
                serverSocket.setReuseAddress(true);
                serverSocket.bind(new InetSocketAddress("0.0.0.0", PORT));
                while (serverRunning && !serverSocket.isClosed()) {
                    Socket sock = serverSocket.accept();
                    new Thread(() -> handleClient(sock)).start();
                }
            } catch (Throwable ignored) {
            } finally {
                serverRunning = false;
            }
        }).start();
    }

    private void stopHttpServer() {
        serverRunning = false;
        try {
            if (serverSocket != null) serverSocket.close();
        } catch (Throwable ignored) {}
    }

    private void handleClient(Socket sock) {
        try {
            sock.setSoTimeout(5000);
            sock.setTcpNoDelay(true);
            InputStream in = sock.getInputStream();
            BufferedReader br = new BufferedReader(new InputStreamReader(in, StandardCharsets.UTF_8));
            String reqLine = br.readLine();
            if (reqLine == null) { sock.close(); return; }
            String[] parts = reqLine.split(" ");
            String method = parts.length > 0 ? parts[0] : "GET";
            String fullPath = parts.length > 1 ? parts[1] : "/";

            int contentLength = 0;
            String line;
            while ((line = br.readLine()) != null && !line.isEmpty()) {
                if (line.toLowerCase().startsWith("content-length:")) {
                    try { contentLength = Integer.parseInt(line.substring(15).trim()); } catch (Exception ignored) {}
                }
            }
            String body = "";
            if (contentLength > 0 && contentLength < 8192) {
                char[] buf = new char[contentLength];
                int read = 0;
                while (read < contentLength) {
                    int n = br.read(buf, read, contentLength - read);
                    if (n <= 0) break;
                    read += n;
                }
                body = new String(buf, 0, read);
            }

            String path = fullPath;
            Map<String, String> q = new LinkedHashMap<>();
            int qi = fullPath.indexOf('?');
            if (qi >= 0) {
                path = fullPath.substring(0, qi);
                for (String pair : fullPath.substring(qi + 1).split("&")) {
                    int eq = pair.indexOf('=');
                    if (eq > 0) {
                        q.put(
                            URLDecoder.decode(pair.substring(0, eq), "UTF-8"),
                            URLDecoder.decode(pair.substring(eq + 1), "UTF-8")
                        );
                    }
                }
            }

            String pin = q.get("pin");
            if (pin == null || !pin.equals(pairingPin)) {
                writeJson(sock, 401, "{\"error\":\"invalid_pin\"}");
                return;
            }

            if ("/status".equals(path)) {
                JSONObject o = new JSONObject();
                o.put("ok", true);
                o.put("listener", serviceConnected);
                o.put("threads", THREADS.size());
                writeJson(sock, 200, o.toString());
            } else if ("/chats".equals(path)) {
                JSONArray arr = new JSONArray();
                synchronized (THREADS) {
                    List<ThreadData> list = new ArrayList<>(THREADS.values());
                    Collections.sort(list, (a, b) -> Long.compare(b.lastTs, a.lastTs));
                    for (ThreadData td : list) {
                        JSONObject o = new JSONObject();
                        o.put("id", td.id);
                        o.put("title", td.title);
                        o.put("lastText", td.lastText == null ? "" : td.lastText);
                        o.put("ts", td.lastTs);
                        o.put("unread", td.unread);
                        o.put("canReply", td.replyIntent != null && td.remoteInputs != null);
                        arr.put(o);
                    }
                }
                writeJson(sock, 200, arr.toString());
            } else if ("/messages".equals(path)) {
                String id = q.get("id");
                JSONArray arr = new JSONArray();
                synchronized (THREADS) {
                    ThreadData td = THREADS.get(id);
                    if (td != null) {
                        td.unread = 0;
                        for (Msg m : td.messages) {
                            JSONObject o = new JSONObject();
                            o.put("sender", m.sender);
                            o.put("text", m.text);
                            o.put("ts", m.ts);
                            o.put("fromMe", m.fromMe);
                            arr.put(o);
                        }
                    }
                }
                writeJson(sock, 200, arr.toString());
            } else if ("/reply".equals(path) && "POST".equals(method)) {
                String id = q.get("id");
                boolean ok = sendReply(id, body);
                writeJson(sock, ok ? 200 : 400, ok ? "{\"ok\":true}" : "{\"ok\":false}");
            } else {
                writeJson(sock, 404, "{\"error\":\"not_found\"}");
            }
        } catch (Throwable ignored) {
            try { sock.close(); } catch (Throwable ignored2) {}
        }
    }

    private void writeJson(Socket sock, int code, String json) throws Exception {
        byte[] bytes = json.getBytes(StandardCharsets.UTF_8);
        String reason = code == 200 ? "OK" : (code == 401 ? "Unauthorized" : "Error");
        String hdr = "HTTP/1.1 " + code + " " + reason + "\r\n"
            + "Content-Type: application/json; charset=utf-8\r\n"
            + "Content-Length: " + bytes.length + "\r\n"
            + "Connection: close\r\n\r\n";
        OutputStream out = sock.getOutputStream();
        out.write(hdr.getBytes(StandardCharsets.UTF_8));
        out.write(bytes);
        out.flush();
        sock.close();
    }
}
