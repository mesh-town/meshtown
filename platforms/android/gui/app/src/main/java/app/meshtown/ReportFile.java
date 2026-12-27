package app.meshtown;

import android.content.ContentProvider;
import android.content.ContentValues;
import android.content.Context;
import android.database.Cursor;
import android.database.MatrixCursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.provider.OpenableColumns;
import java.io.File;
import java.io.FileNotFoundException;

/** Gives the support report to the app that the user picks in the share sheet, by a granted URI, to read only. */
public class ReportFile extends ContentProvider {
    static final String NAME = "meshtown-report.txt";
    static final String TYPE = "text/plain";

    static Uri uri() {
        return Uri.parse("content://app.meshtown.report/" + NAME);
    }

    private static File file(Context c) {
        return new File(c.getCacheDir(), NAME);
    }

    static boolean readOnly(String mode) {
        return "r".equals(mode);
    }

    @Override
    public boolean onCreate() {
        return true;
    }

    @Override
    public ParcelFileDescriptor openFile(Uri uri, String mode) throws FileNotFoundException {
        if (!readOnly(mode)) {
            throw new SecurityException("read only");
        }
        return ParcelFileDescriptor.open(file(getContext()), ParcelFileDescriptor.MODE_READ_ONLY);
    }

    @Override
    public String getType(Uri uri) {
        return TYPE;
    }

    /** Mail and chat apps ask for the name and the size of the file here. */
    @Override
    public Cursor query(Uri uri, String[] projection, String selection, String[] args, String order) {
        String[] columns = projection != null ? projection
                : new String[] {OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE};
        Object[] row = new Object[columns.length];
        for (int i = 0; i < columns.length; i++) {
            row[i] = value(columns[i]);
        }
        MatrixCursor cursor = new MatrixCursor(columns, 1);
        cursor.addRow(row);
        return cursor;
    }

    private Object value(String column) {
        if (OpenableColumns.DISPLAY_NAME.equals(column)) {
            return NAME;
        }
        return OpenableColumns.SIZE.equals(column) ? file(getContext()).length() : null;
    }

    @Override
    public Uri insert(Uri uri, ContentValues values) {
        return null;
    }

    @Override
    public int update(Uri uri, ContentValues values, String selection, String[] args) {
        return 0;
    }

    @Override
    public int delete(Uri uri, String selection, String[] args) {
        return 0;
    }
}
