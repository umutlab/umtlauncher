package net.legacylauncher.ui.login;

import javax.swing.*;
import java.awt.*;
import java.awt.geom.RoundRectangle2D;

import static net.legacylauncher.util.SwingUtil.magnify;

public final class LoginStyle {
    private static final Color INK = new Color(0x101C29);
    private static final Color MINT = new Color(0x5FF1BD);
    private static final Color TEXT = new Color(0xE9F3FC);
    private static final String BUTTON = "arc: 14; borderWidth: 0; focusWidth: 2; focusColor: #8EBBFF;";

    private LoginStyle() {}

    public static void primary(JButton button) {
        button.putClientProperty("FlatLaf.style", BUTTON +
                "background: #5FF1BD; foreground: #092E29; hoverBackground: #86FFCF; pressedBackground: #37CFA1");
        button.setFont(button.getFont().deriveFont(Font.BOLD, magnify(17f)));
    }

    public static void tool(JButton button) {
        button.putClientProperty("FlatLaf.style", BUTTON +
                "background: #24364A; foreground: #E9F3FC; hoverBackground: #354E67; pressedBackground: #405B70");
    }

    static void layout(JPanel panel, JLabel accountLabel, JComboBox<?> accounts,
                       JLabel versionLabel, JComboBox<?> versions, JPanel options, JPanel actions) {
        field(panel, accountLabel, accounts);
        panel.add(Box.createVerticalStrut(magnify(12)));
        field(panel, versionLabel, versions);
        panel.add(Box.createVerticalStrut(magnify(14)));
        for (Component option : options.getComponents()) {
            if (option instanceof JCheckBox) {
                option.setForeground(TEXT);
                option.setFont(option.getFont().deriveFont(magnify(13f)));
            }
        }
        row(panel, options, 50);
        panel.add(Box.createVerticalStrut(magnify(14)));
        row(panel, actions, 106);
    }

    private static void field(JPanel panel, JLabel label, JComboBox<?> combo) {
        label.setLabelFor(combo);
        label.setForeground(new Color(0xB8CCDD));
        label.setFont(label.getFont().deriveFont(Font.BOLD, magnify(12f)));
        row(panel, label, 22);
        combo.setFont(combo.getFont().deriveFont(magnify(14f)));
        combo.putClientProperty("FlatLaf.style", "arc: 14; background: #1D2E40; foreground: #F2F8FF;" +
                "borderColor: #385168; focusedBorderColor: #5FF1BD; buttonStyle: none;" +
                "buttonBackground: #1D2E40; buttonArrowColor: #B8CCDD; padding: 3,10,3,8");
        row(panel, combo, 40);
    }

    private static void row(JPanel panel, JComponent item, int height) {
        item.setAlignmentX(Component.CENTER_ALIGNMENT);
        item.setMinimumSize(new Dimension(0, magnify(height)));
        item.setPreferredSize(new Dimension(magnify(312), magnify(height)));
        item.setMaximumSize(new Dimension(Integer.MAX_VALUE, magnify(height)));
        panel.add(item);
    }

    static void paint(Graphics graphics, int width, int height) {
        Graphics2D g = (Graphics2D) graphics.create();
        try {
            g.scale(width / 360d, height / 426d);
            g.setRenderingHint(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_ON);
            Shape card = new RoundRectangle2D.Float(1, 1, 358, 424, 36, 36);
            g.setColor(INK);
            g.fill(card);
            g.clip(card);
            g.setPaint(new GradientPaint(100, 0, INK, 350, 80, new Color(0x236274)));
            g.fillRect(0, 0, 360, 76);
            g.setColor(new Color(0xC5FFF0));
            g.fillOval(284, 16, 26, 26);
            for (int i = 0; i < 16; i++) {
                g.fillRect(222 + (i * 37) % 126, 7 + (i * i * 7 + i * 3) % 39, 2, 2);
            }
            g.setColor(new Color(0x194054));
            g.fillPolygon(new int[]{185, 245, 266, 302, 360, 360},
                    new int[]{76, 37, 54, 30, 61, 76}, 6);
            g.setColor(INK);
            for (int x = 210; x < 370; x += 12) {
                int top = 40 + (x * 7) % 29;
                for (int y = top; y < 76; y += 4) {
                    int half = (y - top) / 3 + 2;
                    g.fillRect(x - half, y, 2 * half, 4);
                }
            }
            g.fillRect(0, 74, 360, 5);
            g.setColor(MINT);
            g.fillRect(26, 25, 8, 24);
            g.fillRect(46, 25, 8, 24);
            g.fillRect(30, 45, 20, 8);
            g.setFont(new Font(Font.DIALOG, Font.BOLD, 19));
            g.setRenderingHint(RenderingHints.KEY_TEXT_ANTIALIASING, RenderingHints.VALUE_TEXT_ANTIALIAS_ON);
            g.drawString("UMT", 66, 46);
            g.setColor(TEXT);
            g.drawString("LAUNCHER", 66 + g.getFontMetrics().stringWidth("UMT"), 46);
            g.setColor(new Color(0x435C70));
            g.draw(card);
        } finally {
            g.dispose();
        }
    }
}
