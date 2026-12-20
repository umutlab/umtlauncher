package net.legacylauncher.ui.login.buttons;

import net.legacylauncher.ui.block.BlockablePanel;
import net.legacylauncher.ui.login.LoginForm;
import net.legacylauncher.ui.login.LoginStyle;
import net.legacylauncher.util.SwingUtil;

import javax.swing.*;
import java.awt.*;

import static net.legacylauncher.util.SwingUtil.updateUINullable;

public class ButtonPanel extends BlockablePanel {
    private static final long serialVersionUID = -2155145867054136409L;
    public final PlayButton play;
    private final JPanel manageButtonsPanel;
    public final SupportButton support;
    public final FolderButton folder;
    public final RefreshButton refresh;
    public final SettingsButton settings;
    public final CancelAutoLoginButton cancel;
    private ButtonPanel.ButtonPanelState state;

    public ButtonPanel(LoginForm lf) {
        boolean letUserDoWhatHeWants = !lf.global.getBoolean("gui.settings.blocked");
        BorderLayout lm = new BorderLayout(0, SwingUtil.magnify(10));
        setLayout(lm);
        setOpaque(false);
        play = new PlayButton(lf);
        add("Center", play);
        cancel = new CancelAutoLoginButton(lf);
        manageButtonsPanel = new JPanel(new GridLayout(1, 0, SwingUtil.magnify(8), 0));
        manageButtonsPanel.setOpaque(false);
        support = new SupportButton(lf);
        manageButtonsPanel.add(support);
        folder = new FolderButton(lf);
        if (letUserDoWhatHeWants) {
            manageButtonsPanel.add(folder);
        }

        refresh = new RefreshButton(lf);
        manageButtonsPanel.add(refresh);
        settings = new SettingsButton(lf);
        if (letUserDoWhatHeWants) {
            manageButtonsPanel.add(settings);
        }

        for (JButton tool : new JButton[]{support, folder, refresh, settings, cancel}) {
            LoginStyle.tool(tool);
        }
        manageButtonsPanel.setPreferredSize(SwingUtil.magnify(new Dimension(1, 40)));
        cancel.setPreferredSize(manageButtonsPanel.getPreferredSize());
        setState(lf.autologin.isEnabled() ? ButtonPanel.ButtonPanelState.AUTOLOGIN_CANCEL : ButtonPanel.ButtonPanelState.MANAGE_BUTTONS);
    }

    public ButtonPanel.ButtonPanelState getState() {
        return state;
    }

    public void setState(ButtonPanel.ButtonPanelState state) {
        if (state == null) {
            throw new NullPointerException();
        } else if (this.state != state) {
            this.state = state;
            switch (state) {
                case AUTOLOGIN_CANCEL:
                    remove(manageButtonsPanel);
                    add("South", cancel);
                    break;
                case MANAGE_BUTTONS:
                    remove(cancel);
                    add("South", manageButtonsPanel);
                    break;
                default:
                    throw new IllegalArgumentException("Unknown state: " + state);
            }

            revalidate();
            repaint();
        }
    }

    @Override
    public void updateUI() {
        updateUINullable(manageButtonsPanel, cancel);
        super.updateUI();
    }

    public enum ButtonPanelState {
        AUTOLOGIN_CANCEL,
        MANAGE_BUTTONS
    }
}
