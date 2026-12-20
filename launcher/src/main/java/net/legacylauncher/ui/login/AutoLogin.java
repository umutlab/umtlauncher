package net.legacylauncher.ui.login;

import net.legacylauncher.ui.login.buttons.ButtonPanel;
import javax.swing.SwingUtilities;
import javax.swing.Timer;

public class AutoLogin implements LoginForm.LoginProcessListener {
    public static final int DEFAULT_TIMEOUT = 3;
    public static final int MIN_TIMEOUT = 2;
    public static final int MAX_TIMEOUT = 10;
    private boolean enabled;
    private final int timeout;
    private int sec;
    private final Timer timer;
    private final LoginForm loginForm;

    AutoLogin(LoginForm lf) {
        loginForm = lf;
        enabled = lf.global.getBoolean("login.auto");
        int configured = lf.global.getInteger("login.auto.timeout");
        timeout = configured < MIN_TIMEOUT || configured > MAX_TIMEOUT ? DEFAULT_TIMEOUT : configured;
        timer = new Timer(1000, event -> {
            if (--sec == 0) {
                setActive(false);
                loginForm.startLauncher();
            } else {
                loginForm.buttons.cancel.setText("loginform.cancel", sec);
            }
        });
    }

    public void setActive(boolean active) {
        if (!SwingUtilities.isEventDispatchThread()) {
            SwingUtilities.invokeLater(() -> setActive(active));
            return;
        }
        if (active && enabled && !timer.isRunning()) {
            sec = timeout;
            loginForm.buttons.cancel.setText("loginform.cancel", sec);
            loginForm.buttons.setState(ButtonPanel.ButtonPanelState.AUTOLOGIN_CANCEL);
            timer.start();
        } else if (!active) {
            timer.stop();
            loginForm.buttons.setState(ButtonPanel.ButtonPanelState.MANAGE_BUTTONS);
        }
    }

    public boolean isActive() {
        return timer.isRunning();
    }

    public void setEnabled(boolean enabled) {
        if (this.enabled != enabled) {
            this.enabled = enabled;
            if (!enabled) setActive(false);

            if (loginForm.checkbox.autologin.isSelected() != enabled) {
                loginForm.checkbox.autologin.setSelected(enabled);
            }

            loginForm.global.set("login.auto", enabled);
        }
    }

    public boolean isEnabled() {
        return enabled;
    }

    public int getTimeout() {
        return timeout;
    }

    public void loggingIn() throws LoginException {
        setActive(false);
    }

    public void loginFailed() {
    }

    public void loginSucceed() {
    }
}
