package net.legacylauncher.ui.login;

import org.junit.jupiter.api.Test;

import javax.swing.*;
import java.awt.*;

import static org.junit.jupiter.api.Assertions.*;

class LoginStyleTest {
    @Test
    void fieldsHaveLabelsAndFitTheCard() throws Exception {
        SwingUtilities.invokeAndWait(() -> {
            JPanel panel = new JPanel();
            panel.setLayout(new BoxLayout(panel, BoxLayout.PAGE_AXIS));
            panel.setBorder(BorderFactory.createEmptyBorder(86, 24, 20, 24));
            panel.setSize(360, 426);
            JLabel account = new JLabel("Hesap");
            JLabel version = new JLabel("Sürüm");
            JComboBox<String> accounts = new JComboBox<>();
            JComboBox<String> versions = new JComboBox<>();
            JPanel actions = new JPanel();
            LoginStyle.layout(panel, account, accounts, version, versions, new JPanel(), actions);
            panel.doLayout();
            assertSame(accounts, account.getLabelFor());
            assertSame(versions, version.getLabelFor());
            int bottom = 86;
            for (Component component : panel.getComponents()) {
                assertTrue(component.getY() >= bottom);
                bottom = component.getY() + component.getHeight();
            }
            assertTrue(bottom <= 406);
            assertEquals(312, versions.getWidth());
        });
    }
}
