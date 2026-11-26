package id.angonan;

import android.app.WallpaperManager;
import android.content.Context;
import android.content.ContextWrapper;
import android.os.Build;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import java.io.FileInputStream;
import java.io.InputStream;
import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.lang.reflect.Method;

/**
 * Sets the wallpaper from an image file. Runs as the shell user through app_process, which holds
 * SET_WALLPAPER on Android 6 and later, so no app has to be installed.
 *
 * <p>Usage: {@code CLASSPATH=wallpaper.jar app_process / id.angonan.Wallpaper <png> <which>}, with
 * which = 1 home screen, 2 lock screen, 3 both. Prints "ok" on success.
 *
 * <p>Built by scripts/build-wallpaper-helper.mjs into wallpaper.jar next to this file.
 */
public final class Wallpaper {
    private static final String SHELL = "com.android.shell";

    /** The wallpaper service checks that the calling package belongs to the calling uid. */
    private static final class ShellContext extends ContextWrapper {
        ShellContext(Context base) {
            super(base);
        }

        @Override
        public String getPackageName() {
            return SHELL;
        }

        @Override
        public String getOpPackageName() {
            return SHELL;
        }
    }

    public static void main(String[] args) {
        try {
            if (args.length != 2) throw new IllegalArgumentException("usage: <png> <which>");
            int which = Integer.parseInt(args[1]);
            if (which < 1 || which > 3) throw new IllegalArgumentException("which: 1, 2 or 3");
            WallpaperManager manager = manager();
            try (InputStream in = new FileInputStream(args[0])) {
                if (Build.VERSION.SDK_INT >= 24) {
                    if (manager.setStream(in, null, true, which) == 0) throw new IllegalStateException("refused");
                } else {
                    // Android 6 has one wallpaper for both screens.
                    manager.setStream(in);
                }
            }
            System.out.println("ok");
            System.exit(0);
        } catch (Throwable e) {
            Throwable cause = e.getCause() != null ? e.getCause() : e;
            System.out.println("error: " + cause);
            System.exit(1);
        }
    }

    private static WallpaperManager manager() throws Exception {
        Looper.prepareMainLooper();
        Class<?> threadClass = Class.forName("android.app.ActivityThread");
        Constructor<?> create = threadClass.getDeclaredConstructor();
        create.setAccessible(true);
        Object thread = create.newInstance();
        Field current = threadClass.getDeclaredField("sCurrentActivityThread");
        current.setAccessible(true);
        current.set(null, thread);
        Field system = threadClass.getDeclaredField("mSystemThread");
        system.setAccessible(true);
        system.setBoolean(thread, true);
        Context context = new ShellContext((Context) threadClass.getDeclaredMethod("getSystemContext").invoke(thread));
        Handler handler = new Handler(Looper.getMainLooper());
        // WallpaperManager.getInstance would use the package of the system context.
        for (Constructor<?> c : WallpaperManager.class.getDeclaredConstructors()) {
            Class<?>[] p = c.getParameterTypes();
            c.setAccessible(true);
            if (p.length == 3 && p[1] == Context.class && p[2] == Handler.class) {
                return (WallpaperManager) c.newInstance(service(), context, handler);
            }
            if (p.length == 2 && p[0] == Context.class && p[1] == Handler.class) {
                return (WallpaperManager) c.newInstance(context, handler);
            }
        }
        throw new IllegalStateException("no WallpaperManager constructor");
    }

    private static Object service() throws Exception {
        Method get = Class.forName("android.os.ServiceManager").getMethod("getService", String.class);
        Method asInterface = Class.forName("android.app.IWallpaperManager$Stub").getMethod("asInterface", IBinder.class);
        return asInterface.invoke(null, get.invoke(null, "wallpaper"));
    }
}
