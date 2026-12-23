import java.util.List;
import javax.swing.JFrame;

/**
 * Stands in for Minecraft: a window with the same `--gameDir` argument. With
 * `--loading` it takes some seconds to open. It says so when it is open.
 */
public class FakeGame {
    public static void main(String[] args) throws InterruptedException {
        int loading = List.of(args).indexOf("--loading");
        if (loading >= 0) {
            Thread.sleep(1000 * Integer.parseInt(args[loading + 1]));
        }
        JFrame window = new JFrame("Stand-in for Minecraft");
        window.setDefaultCloseOperation(JFrame.EXIT_ON_CLOSE);
        window.setSize(400, 200);
        window.setVisible(true);
        System.out.println("open");
        System.out.flush();
    }
}
