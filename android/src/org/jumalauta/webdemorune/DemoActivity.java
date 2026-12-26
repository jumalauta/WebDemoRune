package org.jumalauta.webdemorune;

import android.app.Activity;
import android.content.res.AssetFileDescriptor;
import android.content.res.AssetManager;
import android.graphics.Bitmap;
import android.graphics.Color;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.util.Log;
import android.util.Xml;
import android.view.KeyEvent;
import android.view.View;
import android.view.Window;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;
import android.webkit.ConsoleMessage;
import android.webkit.JavascriptInterface;
import android.webkit.RenderProcessGoneDetail;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.FileNotFoundException;
import java.io.FilterInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.HashMap;
import java.util.Locale;
import java.util.Map;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import org.json.JSONArray;
import org.json.JSONObject;
import org.xmlpull.v1.XmlPullParser;

/**
 * Plays the demo in assets/demo/ once, fullscreen, in the system WebView. It closes when the
 * demo signals its end (a URL with webdemoexe_exit or webdemorune_exit, as on the desktop), on
 * Escape (unless webdemorune.xml has propagatekeys), on Back, and when it leaves the screen.
 *
 * Started with a "check" extra (seconds), it reports the page's state to logcat instead, as the
 * desktop player's --check does: adb shell am start -n PACKAGE/org.jumalauta.webdemorune.DemoActivity --es check 20
 */
public final class DemoActivity extends Activity {
    static final String TAG = "WebDemoRune";
    /** Android reserves this host for apps' own content: it never reaches the network. */
    static final String HOST = "appassets.androidplatform.net";
    static final Pattern EXIT = Pattern.compile("webdemo(exe|rune)_exit");
    static final Pattern RANGE = Pattern.compile("bytes=(\\d*)-(\\d*)");

    private final Handler handler = new Handler(Looper.getMainLooper());
    private final Map<String, Long> lengths = new HashMap<>();
    private WebView web;
    private boolean propagateKeys;
    private boolean devtools;
    private double checkSeconds;
    private volatile String lastStatus = "null";
    private boolean done;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        Window window = getWindow();
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        if (Build.VERSION.SDK_INT >= 28) {
            window.getAttributes().layoutInDisplayCutoutMode =
                    WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
        }
        readSettings();
        String check = getIntent().getStringExtra("check");
        if (check != null) {
            try {
                checkSeconds = Math.max(1, Double.parseDouble(check));
            } catch (NumberFormatException e) {
                checkSeconds = 20;
            }
        }
        if (devtools) WebView.setWebContentsDebuggingEnabled(true);

        try {
            web = new WebView(this);
        } catch (RuntimeException e) {
            // no WebView provider installed or enabled
            Log.e(TAG, "the system WebView is not available", e);
            finish();
            return;
        }
        web.setBackgroundColor(Color.BLACK);
        WebSettings s = web.getSettings();
        s.setJavaScriptEnabled(true);
        s.setDomStorageEnabled(true);
        s.setMediaPlaybackRequiresUserGesture(false);
        s.setAllowFileAccess(false);
        s.setAllowContentAccess(false);
        s.setSupportZoom(false);
        s.setTextZoom(100);
        web.setWebViewClient(new Client());
        web.setWebChromeClient(new Chrome());
        if (checkSeconds > 0) {
            web.addJavascriptInterface(new Ipc(), "ipc");
            handler.postDelayed(() -> report(false), (long) (checkSeconds * 1000));
        }
        setContentView(web);
        hideSystemBars();

        String url = "https://" + HOST + "/index.html";
        Log.i(TAG, "playing " + url);
        web.loadUrl(url);
    }

    @Override
    public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        if (hasFocus) hideSystemBars();
    }

    /**
     * A demo is watched in one go: once it leaves the screen, it is over. A configuration change
     * Android won't hand to a running activity (such as a new wallpaper's colour theme) stops it
     * too, but to start it again at once, and then the demo starts over.
     */
    @Override
    protected void onStop() {
        super.onStop();
        if (isChangingConfigurations()) return;
        if (checkSeconds > 0 && !done) report(false);
        if (!isFinishing()) finish();
    }

    @Override
    protected void onDestroy() {
        handler.removeCallbacksAndMessages(null);
        if (web != null) {
            web.destroy();
            web = null;
        }
        super.onDestroy();
    }

    @Override
    public boolean dispatchKeyEvent(KeyEvent event) {
        if (!propagateKeys && event.getKeyCode() == KeyEvent.KEYCODE_ESCAPE) {
            if (event.getAction() == KeyEvent.ACTION_DOWN) quit(false);
            return true;
        }
        return super.dispatchKeyEvent(event);
    }

    private void quit(boolean pageAsked) {
        if (pageAsked) Log.i(TAG, "the page asked to quit");
        if (checkSeconds > 0 && !done) {
            report(pageAsked);
        } else if (!isFinishing()) {
            finish();
        }
    }

    @SuppressWarnings("deprecation")
    private void hideSystemBars() {
        Window window = getWindow();
        if (Build.VERSION.SDK_INT >= 30) {
            window.setDecorFitsSystemWindows(false);
            WindowInsetsController c = window.getInsetsController();
            if (c != null) {
                c.hide(WindowInsets.Type.systemBars());
                c.setSystemBarsBehavior(WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
            }
        } else {
            window.getDecorView().setSystemUiVisibility(View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
                    | View.SYSTEM_UI_FLAG_FULLSCREEN | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                    | View.SYSTEM_UI_FLAG_LAYOUT_STABLE | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
                    | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION);
        }
    }

    /** webdemorune.xml, as the desktop player reads it; only propagatekeys and devtools apply here. */
    private void readSettings() {
        try (InputStream in = getAssets().open("webdemorune.xml")) {
            XmlPullParser p = Xml.newPullParser();
            p.setInput(in, "UTF-8");
            String name = null;
            StringBuilder text = new StringBuilder();
            for (int e = p.getEventType(); e != XmlPullParser.END_DOCUMENT; e = p.next()) {
                if (e == XmlPullParser.START_TAG) {
                    name = p.getName().toLowerCase(Locale.ROOT);
                    text.setLength(0);
                } else if (e == XmlPullParser.TEXT) {
                    text.append(p.getText());
                } else if (e == XmlPullParser.END_TAG && name != null) {
                    String v = text.toString().trim().toLowerCase(Locale.ROOT);
                    boolean on = !(v.equals("false") || v.equals("0") || v.equals("no") || v.equals("off"));
                    if (name.equals("propagatekeys")) propagateKeys = on;
                    if (name.equals("devtools")) devtools = on;
                    name = null;
                }
            }
        } catch (Exception e) {
            Log.w(TAG, "could not read webdemorune.xml: " + e);
        }
    }

    // --- serving assets/demo/ ---

    private WebResourceResponse serve(WebResourceRequest request) {
        Uri url = request.getUrl();
        if (!"https".equals(url.getScheme()) || !HOST.equals(url.getHost())) return null;
        String path = url.getPath();
        if (path == null || path.isEmpty()) path = "/";
        if (path.endsWith("/")) path += "index.html";
        if (path.contains("/../") || path.endsWith("/..")) return status(400, "Bad Request");
        String asset = "demo" + path;
        String mime = mime(path);
        Map<String, String> headers = new HashMap<>();
        headers.put("Accept-Ranges", "bytes");
        AssetManager assets = getAssets();
        try {
            String range = header(request, "Range");
            if (range != null) {
                Matcher m = RANGE.matcher(range.trim());
                long total = length(asset);
                if (m.matches() && total >= 0 && !(m.group(1).isEmpty() && m.group(2).isEmpty())) {
                    long start, end;
                    if (m.group(1).isEmpty()) {
                        start = Math.max(0, total - Long.parseLong(m.group(2)));
                        end = total - 1;
                    } else {
                        start = Long.parseLong(m.group(1));
                        end = m.group(2).isEmpty() ? total - 1 : Math.min(Long.parseLong(m.group(2)), total - 1);
                    }
                    if (start > end) {
                        headers.put("Content-Range", "bytes */" + total);
                        return new WebResourceResponse(mime, null, 416, "Range Not Satisfiable", headers,
                                new ByteArrayInputStream(new byte[0]));
                    }
                    // The stream starts at byte 0 all the same: WebView skips to the range's start
                    // itself (and a stream already moved there would lose those bytes twice).
                    headers.put("Content-Range", "bytes " + start + "-" + end + "/" + total);
                    headers.put("Content-Length", Long.toString(end - start + 1));
                    return new WebResourceResponse(mime, null, 206, "Partial Content", headers,
                            new Limited(assets.open(asset), end + 1));
                }
            }
            InputStream in = assets.open(asset);
            if (checkSeconds > 0 && path.equals("/index.html")) in = withCheckScript(in);
            return new WebResourceResponse(mime, null, 200, "OK", headers, in);
        } catch (FileNotFoundException e) {
            // WebView asks for a favicon by itself; any other missing file is the demo's
            if (!path.equals("/favicon.ico")) Log.w(TAG, "not found: " + path);
            return status(404, "Not Found");
        } catch (IOException e) {
            Log.w(TAG, "could not read " + path + ": " + e);
            return status(500, "Internal Server Error");
        }
    }

    private static WebResourceResponse status(int code, String reason) {
        return new WebResourceResponse("text/plain", "utf-8", code, reason, new HashMap<>(),
                new ByteArrayInputStream(reason.getBytes(StandardCharsets.UTF_8)));
    }

    private static String header(WebResourceRequest request, String name) {
        Map<String, String> h = request.getRequestHeaders();
        if (h == null) return null;
        for (Map.Entry<String, String> e : h.entrySet()) {
            if (e.getKey() != null && e.getKey().equalsIgnoreCase(name)) return e.getValue();
        }
        return null;
    }

    /** An asset's size: stored (uncompressed) assets know it, compressed ones are counted once. */
    private long length(String asset) throws IOException {
        synchronized (lengths) {
            Long known = lengths.get(asset);
            if (known != null) return known;
        }
        long n;
        try (AssetFileDescriptor fd = getAssets().openFd(asset)) {
            n = fd.getLength();
        } catch (FileNotFoundException e) {
            // compressed in the APK (or missing: then open() below throws too)
            n = 0;
            byte[] buf = new byte[65536];
            try (InputStream in = getAssets().open(asset)) {
                for (int r; (r = in.read(buf)) > 0; ) n += r;
            }
        }
        synchronized (lengths) {
            lengths.put(asset, n);
        }
        return n;
    }

    /** Ends a stream after a given number of bytes (read or skipped), for range responses. */
    private static final class Limited extends FilterInputStream {
        private long left;

        Limited(InputStream in, long left) {
            super(in);
            this.left = left;
        }

        @Override
        public int read() throws IOException {
            if (left <= 0) return -1;
            int b = super.read();
            if (b >= 0) left--;
            return b;
        }

        @Override
        public int read(byte[] b, int off, int len) throws IOException {
            if (left <= 0) return -1;
            int r = super.read(b, off, (int) Math.min(len, left));
            if (r > 0) left -= r;
            return r;
        }

        @Override
        public int available() throws IOException {
            return (int) Math.min(super.available(), left);
        }

        @Override
        public long skip(long n) throws IOException {
            long s = super.skip(Math.min(n, left));
            if (s > 0) left -= s;
            return s;
        }
    }

    static String mime(String path) {
        String p = path.toLowerCase(Locale.ROOT);
        String ext = p.substring(p.lastIndexOf('.') + 1);
        switch (ext) {
            case "html": case "htm": return "text/html";
            case "js": case "mjs": return "text/javascript";
            case "css": return "text/css";
            case "json": case "map": return "application/json";
            case "wasm": return "application/wasm";
            case "xml": return "application/xml";
            case "txt": case "glsl": case "vert": case "frag": case "vs": case "fs": case "mtl": case "obj":
                return "text/plain";
            case "png": return "image/png";
            case "jpg": case "jpeg": return "image/jpeg";
            case "gif": return "image/gif";
            case "webp": return "image/webp";
            case "avif": return "image/avif";
            case "svg": return "image/svg+xml";
            case "ico": return "image/x-icon";
            case "mp3": return "audio/mpeg";
            case "ogg": case "oga": return "audio/ogg";
            case "wav": return "audio/wav";
            case "m4a": case "aac": return "audio/mp4";
            case "flac": return "audio/flac";
            case "mp4": case "m4v": return "video/mp4";
            case "webm": return "video/webm";
            case "ttf": return "font/ttf";
            case "otf": return "font/otf";
            case "woff": return "font/woff";
            case "woff2": return "font/woff2";
            case "glb": return "model/gltf-binary";
            case "gltf": return "model/gltf+json";
            default: return "application/octet-stream";
        }
    }

    // --- check mode ---

    /** Puts check.js first in the page's head, so it sees the demo's errors and frames from the start. */
    private InputStream withCheckScript(InputStream page) throws IOException {
        String html = new String(readAll(page), StandardCharsets.UTF_8);
        String script;
        try (InputStream in = getAssets().open("webdemorune-check.js")) {
            script = "<script>" + new String(readAll(in), StandardCharsets.UTF_8) + "</script>";
        }
        Matcher head = Pattern.compile("<head[^>]*>", Pattern.CASE_INSENSITIVE).matcher(html);
        Matcher root = Pattern.compile("<html[^>]*>", Pattern.CASE_INSENSITIVE).matcher(html);
        int at = head.find() ? head.end() : root.find() ? root.end() : 0;
        html = html.substring(0, at) + script + html.substring(at);
        return new ByteArrayInputStream(html.getBytes(StandardCharsets.UTF_8));
    }

    private static byte[] readAll(InputStream in) throws IOException {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        byte[] buf = new byte[65536];
        for (int r; (r = in.read(buf)) > 0; ) out.write(buf, 0, r);
        in.close();
        return out.toByteArray();
    }

    private final class Ipc {
        @JavascriptInterface
        public void postMessage(String message) {
            if (message != null && message.startsWith("status:")) lastStatus = message.substring(7);
        }
    }

    /** Logs the page's last state and the verdict, judged as the desktop player's --check does. */
    private void report(boolean pageAsked) {
        if (done) return;
        done = true;
        String status = lastStatus;
        boolean ok = checkPassed(status);
        Log.i(TAG, "status " + status);
        Log.i(TAG, "check " + (ok ? "passed" : "FAILED") + (pageAsked ? " (the page asked to quit)" : ""));
        if (!isFinishing()) finish();
    }

    static boolean checkPassed(String status) {
        try {
            JSONObject s = new JSONObject(status);
            JSONArray canvas = s.optJSONArray("canvas");
            JSONArray errors = s.optJSONArray("errors");
            return "complete".equals(s.optString("ready"))
                    && s.optBoolean("webgl")
                    && errors != null && errors.length() == 0
                    && !status.contains("ERROR")
                    && canvas != null && canvas.length() == 2 && canvas.optLong(0) > 0 && canvas.optLong(1) > 0
                    && s.optLong("frames") > 0;
        } catch (Exception e) {
            return false;
        }
    }

    // --- WebView callbacks ---

    private final class Client extends WebViewClient {
        @Override
        public WebResourceResponse shouldInterceptRequest(WebView view, WebResourceRequest request) {
            return serve(request);
        }

        @Override
        public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
            String url = request.getUrl().toString();
            if (EXIT.matcher(url).find()) {
                quit(true);
                return true;
            }
            if (HOST.equals(request.getUrl().getHost())) return false;
            Log.i(TAG, "not following a link out of the demo: " + url);
            return true;
        }

        /** Hash and history changes: how the jml-engine says the demo has ended. */
        @Override
        public void doUpdateVisitedHistory(WebView view, String url, boolean isReload) {
            if (url != null && EXIT.matcher(url).find()) quit(true);
        }

        @Override
        public boolean onRenderProcessGone(WebView view, RenderProcessGoneDetail detail) {
            Log.e(TAG, "the web view's renderer " + (detail.didCrash() ? "crashed" : "was stopped"));
            if (web == view) web = null;
            view.destroy();
            if (checkSeconds > 0 && !done) report(false);
            if (!isFinishing()) finish();
            return true;
        }
    }

    private final class Chrome extends WebChromeClient {
        @Override
        public boolean onConsoleMessage(ConsoleMessage m) {
            String line = "console " + m.messageLevel().name().toLowerCase(Locale.ROOT) + ": " + m.message()
                    + " (" + m.sourceId() + ":" + m.lineNumber() + ")";
            if (m.messageLevel() == ConsoleMessage.MessageLevel.ERROR) Log.e(TAG, line);
            else Log.i(TAG, line);
            return true;
        }

        /** Without this, a video shows a grey play button until it starts. */
        @Override
        public Bitmap getDefaultVideoPoster() {
            return Bitmap.createBitmap(1, 1, Bitmap.Config.ARGB_8888);
        }
    }
}
