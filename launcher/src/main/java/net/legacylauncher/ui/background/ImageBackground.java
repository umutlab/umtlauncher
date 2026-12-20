package net.legacylauncher.ui.background;

import lombok.extern.slf4j.Slf4j;
import net.legacylauncher.LegacyLauncher;
import net.legacylauncher.handlers.ExceptionHandler;
import net.legacylauncher.ui.FlatLaf;
import net.legacylauncher.ui.images.Images;
import net.legacylauncher.ui.swing.extended.ExtendedComponentAdapter;
import net.legacylauncher.util.SwingUtil;
import net.legacylauncher.util.U;
import net.legacylauncher.util.shared.FlatLafConfiguration;
import org.apache.commons.io.input.BoundedInputStream;

import javax.imageio.ImageIO;
import javax.imageio.ImageReader;
import javax.imageio.stream.ImageInputStream;
import javax.swing.*;
import java.awt.*;
import java.awt.image.BufferedImage;
import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.net.URL;
import java.net.URLConnection;
import java.nio.file.Files;
import java.util.Iterator;
import java.util.Optional;

@Slf4j
public final class ImageBackground extends JComponent implements ISwingBackground {
    private static final long FILE_MAX_LENGTH = 1024*1024*4;

    private static ImageBackground lastInstance;

    private Image defaultImage, renderedSource;
    private volatile Image currentImage, renderImage;
    private final boolean ready;

    ImageBackground() {
        lastInstance = this;
        addComponentListener(new ExtendedComponentAdapter(this) {
            @Override
            public void onComponentResized() {
                updateRender();
            }
        });
        ready = true;
    }

    public static ImageBackground getLastInstance() {
        return lastInstance;
    }

    public synchronized void wipe() {
        renderedSource = null;
        currentImage = null;
        renderImage = null;
    }

    @Override
    public void onResize() {
        if (getParent() != null) {
            setSize(getParent().getSize());
        }
    }

    @Override
    public void startBackground() {
        updateRender();
    }

    @Override
    public void pauseBackground() {
    }

    @Override
    public void loadBackground(String path) throws Exception {
        if (defaultImage == null) {
            updateDefaultImage();
        }

        Image next = defaultImage;
        if (path != null) {
            try (InputStream input = openBackground(path)) {
                next = readBackground(input);
            } catch (IOException | RuntimeException e) {
                log.warn("Using default background ({})", e.getClass().getSimpleName());
            }
        }
        currentImage = next;
        updateRender();
    }

    private static InputStream openBackground(String path) throws IOException {
        URL url = U.makeURL(path);
        if (url == null) {
            File file = new File(path);
            if (file.length() > FILE_MAX_LENGTH) {
                throw new IOException("Background exceeds 4 MiB");
            }
            return Files.newInputStream(file.toPath());
        }
        URLConnection connection = url.openConnection();
        connection.setConnectTimeout(U.getConnectionTimeout());
        connection.setReadTimeout(U.getReadTimeout());
        return connection.getInputStream();
    }

    static BufferedImage readBackground(InputStream input) throws IOException {
        try (ImageInputStream stream = ImageIO.createImageInputStream(new BoundedInputStream(input, FILE_MAX_LENGTH))) {
            if (stream == null) throw new IOException("Cannot open background");
            Iterator<ImageReader> readers = ImageIO.getImageReaders(stream);
            if (!readers.hasNext()) throw new IOException("Unsupported background");
            ImageReader reader = readers.next();
            try {
                reader.setInput(stream);
                long pixels = (long) reader.getWidth(0) * reader.getHeight(0);
                if (pixels <= 0 || pixels > 16777216L) throw new IOException("Background exceeds 16 megapixels");
                return reader.read(0);
            } finally {
                reader.dispose();
            }
        }
    }

    private synchronized void updateRender() {
        Image image = currentImage;
        if (image == null || getWidth() <= 0 || getHeight() <= 0) return;
        double scale = SwingUtil.getScalingFactor();
        int width = Math.max(1, (int) Math.round(getWidth() * scale));
        int height = Math.max(1, (int) Math.round(getHeight() * scale));
        if (image == renderedSource && renderImage != null &&
                width == renderImage.getWidth(null) && height == renderImage.getHeight(null)) return;
        try {
            renderImage = scaleToCover(image, width, height);
            renderedSource = image;
        } catch (OutOfMemoryError oom) {
            ExceptionHandler.reduceMemory(oom);
            renderImage = Images.ONE_PIX.get();
        }
        repaint();
    }

    static BufferedImage scaleToCover(Image image, int width, int height) {
        BufferedImage scaled = new BufferedImage(width, height, BufferedImage.TYPE_INT_RGB);
        Graphics2D g = scaled.createGraphics();
        try {
            double ratio = Math.max((double) width / image.getWidth(null), (double) height / image.getHeight(null));
            int w = (int) Math.ceil(image.getWidth(null) * ratio);
            int h = (int) Math.ceil(image.getHeight(null) * ratio);
            g.setRenderingHint(RenderingHints.KEY_INTERPOLATION, RenderingHints.VALUE_INTERPOLATION_BILINEAR);
            g.drawImage(image, (width - w) / 2, (height - h) / 2, w, h, null);
        } finally {
            g.dispose();
        }
        return scaled;
    }

    @Override
    protected void paintComponent(Graphics g) {
        Image cached = renderImage;
        if (cached != null) g.drawImage(cached, 0, 0, getWidth(), getHeight(), null);
    }

    @Override
    public void updateUI() {
        if (ready) {
            boolean usesDefaultImage = currentImage == defaultImage;
            defaultImage = null;
            updateDefaultImage();
            if (usesDefaultImage) {
                currentImage = defaultImage;
                updateRender();
            }
        }
        super.updateUI();
    }

    private void updateDefaultImage() {
        String defaultImageName = "plains.jpg";
        if (LegacyLauncher.getInstance() != null) {
            Optional<FlatLafConfiguration> flatLafConfiguration = LegacyLauncher.getInstance().getSettings()
                    .getFlatLafConfiguration();
            Optional<FlatLafConfiguration.Theme> selectedTheme = FlatLaf.getSelectedNowTheme(flatLafConfiguration);
            if(flatLafConfiguration.isPresent() && selectedTheme.isPresent()) {
                defaultImageName = "plains4K.jpg";
                String selectedThemeFile = flatLafConfiguration.get().getThemeFiles().get(selectedTheme.get());
                if (selectedThemeFile != null) {
                    BufferedImage externalBackgroundImage = FlatLaf
                            .loadDefaultBackgroundFromThemeFile(selectedThemeFile);
                    if (externalBackgroundImage != null) {
                        defaultImage = externalBackgroundImage;
                    }
                }
            }
        }
        if (defaultImage == null) {
            defaultImage = Images.loadImageByName(defaultImageName);
        }
    }
}
