package com.kryptx.analyzer;

import android.content.ContentResolver;
import android.content.Context;
import android.database.Cursor;
import android.net.Uri;
import android.provider.OpenableColumns;

import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;

/** Copies a file the user picked (a content:// Uri) into a folder Termux can read. */
public final class FileShare {
    private FileShare() {}

    /** The display name of the picked file, made safe for use as a file name. */
    public static String displayName(Context ctx, Uri uri) {
        String name = null;
        if ("content".equals(uri.getScheme())) {
            try (Cursor c = ctx.getContentResolver().query(uri, new String[] {OpenableColumns.DISPLAY_NAME}, null, null, null)) {
                if (c != null && c.moveToFirst()) name = c.getString(0);
            } catch (RuntimeException ignored) {
                // fall through to the path-based name
            }
        }
        if (name == null || name.isEmpty()) name = uri.getLastPathSegment();
        if (name == null || name.isEmpty()) name = "file";
        return name.replaceAll("[\\\\/:*?\"<>|\\x00-\\x1f]", "_");
    }

    /** Copies the Uri into dir and returns the new file. */
    public static File copyToDir(Context ctx, Uri uri, File dir) throws IOException {
        if (!dir.isDirectory() && !dir.mkdirs()) throw new IOException("cannot create " + dir);
        File out = new File(dir, displayName(ctx, uri));
        ContentResolver r = ctx.getContentResolver();
        try (InputStream in = r.openInputStream(uri)) {
            if (in == null) throw new IOException("cannot open " + uri);
            try (OutputStream os = new FileOutputStream(out)) {
                byte[] buf = new byte[64 * 1024];
                int n;
                while ((n = in.read(buf)) > 0) os.write(buf, 0, n);
            }
        }
        return out;
    }
}
