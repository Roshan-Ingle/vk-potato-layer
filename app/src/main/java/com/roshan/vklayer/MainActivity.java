package com.roshan.vklayer;

import android.app.Activity;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.os.Build;
import android.os.Bundle;
import android.util.TypedValue;
import android.view.View;
import android.view.Window;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;

import java.io.File;

public class MainActivity extends Activity {

    private static final String CMD_ENABLE_LAYER =
            "rish -c \"settings put global enable_gpu_debug_layers 1 && " +
            "settings put global gpu_debug_app net.apex_designs.pb3 && " +
            "settings put global gpu_debug_layer_app com.roshan.vklayer && " +
            "settings put global gpu_debug_layers VK_LAYER_CUSTOM_POTATO\"";

    private static final String CMD_BOOST_60HZ =
            "rish -c \"cmd game set --mode performance --downscale 0.45 net.apex_designs.pb3 && " +
            "settings put global updatable_driver_production_opt_in_apps net.apex_designs.pb3 && " +
            "settings put system min_refresh_rate 60.0 && " +
            "settings put system peak_refresh_rate 60.0 && " +
            "am kill-all\"";

    private static final String CMD_VERIFY =
            "rish -c \"logcat -d -s VkPotato\"";

    private static final String CMD_ROLLBACK =
            "rish -c \"settings delete global enable_gpu_debug_layers; " +
            "settings delete global gpu_debug_app; " +
            "settings delete global gpu_debug_layer_app; " +
            "settings delete global gpu_debug_layers; " +
            "settings put system min_refresh_rate 60.0; " +
            "settings put system peak_refresh_rate 90.0\"";

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);

        Window window = getWindow();
        window.setStatusBarColor(Color.BLACK);
        window.setNavigationBarColor(Color.BLACK);

        ScrollView scroll = new ScrollView(this);
        scroll.setBackgroundColor(Color.BLACK);
        scroll.setFillViewport(true);

        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(Color.BLACK);
        int pad = dp(20);
        root.setPadding(pad, dp(36), pad, dp(36));

        // Header
        TextView title = new TextView(this);
        title.setText("VK_LAYER_CUSTOM_POTATO");
        title.setTextColor(Color.WHITE);
        title.setTextSize(TypedValue.COMPLEX_UNIT_SP, 20);
        title.setTypeface(Typeface.MONOSPACE, Typeface.BOLD);
        root.addView(title);

        TextView subtitle = new TextView(this);
        subtitle.setText("com.roshan.vklayer  •  arm64-v8a  •  v1.0.0");
        subtitle.setTextColor(0xFFB0B0B0);
        subtitle.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12);
        subtitle.setTypeface(Typeface.MONOSPACE);
        subtitle.setPadding(0, dp(4), 0, dp(16));
        root.addView(subtitle);

        // Native library status card
        String libDir = getApplicationInfo().nativeLibraryDir;
        File soFile = new File(libDir, "libVkLayer_potato.so");
        boolean exists = soFile.exists() && soFile.length() > 0;
        String statusText = exists
                ? "STATUS: READY (" + (soFile.length() / 1024) + " KB)\nPATH: " + soFile.getAbsolutePath()
                : "STATUS: MISSING libVkLayer_potato.so\nDIR: " + libDir;

        root.addView(makeCard("NATIVE LAYER BINARY", statusText,
                "Hooks active on Payback 3 (net.apex_designs.pb3):\n" +
                "• vkCreateSampler → mipLodBias +2.5, Anisotropy OFF\n" +
                "• vkCreateGraphicsPipelines → 1x MSAA (auto-fallback)\n" +
                "• vkCreateSwapchainKHR → FIFO + 2 buffers (auto-fallback)"));

        // Command buttons
        root.addView(makeCommandButton("1. COPY ACTIVATE LAYER (rish)", CMD_ENABLE_LAYER, true));
        root.addView(makeCommandButton("2. COPY 60Hz + GAME BOOST (rish)", CMD_BOOST_60HZ, false));
        root.addView(makeCommandButton("3. COPY VERIFY LOGCAT (rish)", CMD_VERIFY, false));
        root.addView(makeCommandButton("4. COPY FULL ROLLBACK (rish)", CMD_ROLLBACK, false));

        TextView note = new TextView(this);
        note.setText("Device: " + Build.MANUFACTURER + " " + Build.MODEL + " (Android " + Build.VERSION.RELEASE + ")\n" +
                "Tap any button above to copy the rish command, paste in Termux 2, then launch Payback 3.");
        note.setTextColor(0xFF8A8A8A);
        note.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11);
        note.setTypeface(Typeface.MONOSPACE);
        note.setPadding(0, dp(16), 0, 0);
        root.addView(note);

        scroll.addView(root);
        setContentView(scroll);
    }

    private View makeCard(String heading, String body, String detail) {
        LinearLayout card = new LinearLayout(this);
        card.setOrientation(LinearLayout.VERTICAL);
        GradientDrawable bg = new GradientDrawable();
        bg.setColor(Color.BLACK);
        bg.setStroke(dp(1), 0xFF333333);
        bg.setCornerRadius(dp(14));
        card.setBackground(bg);
        int p = dp(16);
        card.setPadding(p, p, p, p);

        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.bottomMargin = dp(16);
        card.setLayoutParams(lp);

        TextView h = new TextView(this);
        h.setText(heading);
        h.setTextColor(Color.WHITE);
        h.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12);
        h.setTypeface(Typeface.MONOSPACE, Typeface.BOLD);
        card.addView(h);

        TextView b = new TextView(this);
        b.setText(body);
        b.setTextColor(0xFFE0E0E0);
        b.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11);
        b.setTypeface(Typeface.MONOSPACE);
        b.setPadding(0, dp(8), 0, dp(10));
        card.addView(b);

        TextView d = new TextView(this);
        d.setText(detail);
        d.setTextColor(0xFFA0A0A0);
        d.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11);
        d.setTypeface(Typeface.MONOSPACE);
        card.addView(d);

        return card;
    }

    private View makeCommandButton(String label, final String cmd, boolean primary) {
        TextView btn = new TextView(this);
        btn.setText(label);
        btn.setTypeface(Typeface.MONOSPACE, Typeface.BOLD);
        btn.setTextSize(TypedValue.COMPLEX_UNIT_SP, 13);
        btn.setTextColor(primary ? Color.BLACK : Color.WHITE);

        GradientDrawable bg = new GradientDrawable();
        bg.setColor(primary ? Color.WHITE : Color.BLACK);
        if (!primary) {
            bg.setStroke(dp(1), Color.WHITE);
        }
        bg.setCornerRadius(dp(24));
        btn.setBackground(bg);

        int hPad = dp(18);
        int vPad = dp(14);
        btn.setPadding(hPad, vPad, hPad, vPad);

        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.bottomMargin = dp(12);
        btn.setLayoutParams(lp);

        btn.setOnClickListener(v -> {
            ClipboardManager cm = (ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
            if (cm != null) {
                cm.setPrimaryClip(ClipData.newPlainText("rish_cmd", cmd));
                Toast.makeText(this, "Copied to clipboard", Toast.LENGTH_SHORT).show();
            }
        });

        return btn;
    }

    private int dp(int value) {
        return (int) TypedValue.applyDimension(
                TypedValue.COMPLEX_UNIT_DIP, value, getResources().getDisplayMetrics());
    }
}
