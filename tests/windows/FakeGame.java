import javax.swing.JFrame;

/** Stands in for Minecraft: a window with the same `--gameDir` argument. */
public class FakeGame {
    public static void main(String[] args) {
        JFrame window = new JFrame("Stand-in for Minecraft");
        window.setDefaultCloseOperation(JFrame.EXIT_ON_CLOSE);
        window.setSize(400, 200);
        window.setVisible(true);
    }
}
