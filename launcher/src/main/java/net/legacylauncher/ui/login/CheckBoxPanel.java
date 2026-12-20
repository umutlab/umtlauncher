package net.legacylauncher.ui.login;

import net.legacylauncher.ui.alert.Alert;
import net.legacylauncher.ui.block.BlockablePanel;
import net.legacylauncher.ui.loc.LocalizableCheckbox;
import net.legacylauncher.ui.swing.CheckBoxListener;
import net.legacylauncher.util.SwingUtil;
import net.legacylauncher.util.async.AsyncThread;
import net.minecraft.launcher.updater.VersionSyncInfo;

import javax.swing.*;

public class CheckBoxPanel extends BlockablePanel implements LoginForm.LoginProcessListener {
    private static final long serialVersionUID = 768489049585749260L;
    public final LocalizableCheckbox autologin;
    public final LocalizableCheckbox forceupdate;
    private final LoginForm loginForm;

    CheckBoxPanel(LoginForm lf) {
        BoxLayout lm = new BoxLayout(this, BoxLayout.PAGE_AXIS);
        setLayout(lm);
        setOpaque(false);
        setAlignmentX(0.5F);
        loginForm = lf;
        autologin = new LocalizableCheckbox("loginform.checkbox.autologin", lf.global.getBoolean("login.auto"));
        autologin.addItemListener(new CheckBoxListener() {
            public void itemStateChanged(boolean newstate) {
                loginForm.autologin.setEnabled(newstate);
                if (newstate) {
                    AsyncThread.execute(() -> Alert.showLocMessage("loginform.checkbox.autologin.tip"));
                }

            }
        });
        forceupdate = new LocalizableCheckbox("loginform.checkbox.forceupdate");
        forceupdate.addItemListener(new CheckBoxListener() {
            public void itemStateChanged(boolean newstate) {
                loginForm.buttons.play.updateState();
            }
        });
        add(autologin);
        add(Box.createVerticalStrut(SwingUtil.magnify(5)));
        add(forceupdate);
    }

    public void loggingIn() throws LoginException {
        VersionSyncInfo syncInfo = loginForm.versions.getVersion();
        if (syncInfo != null) {
            boolean supporting = syncInfo.hasRemote();
            boolean installed = syncInfo.isInstalled();
            if (forceupdate.isSelected()) {
                if (!supporting) {
                    Alert.showLocError("forceupdate.local");
                    throw new LoginException("Cannot update local version!");
                }

                if (installed && !Alert.showLocQuestion("forceupdate.question")) {
                    throw new LoginException("User has cancelled force updating.");
                }
            }

        }
    }

    public void loginFailed() {
    }

    public void loginSucceed() {
    }
}
