package net.legacylauncher.ui.background;

import org.junit.jupiter.api.Test;

import javax.imageio.ImageIO;
import java.awt.image.BufferedImage;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;

import static org.junit.jupiter.api.Assertions.*;

class ImageBackgroundTest {
    @Test
    void cropsTheCenterWithoutStretching() {
        BufferedImage source = new BufferedImage(4, 2, BufferedImage.TYPE_INT_RGB);
        source.setRGB(1, 0, 0xFF112233);
        source.setRGB(2, 1, 0xFF445566);
        BufferedImage square = ImageBackground.scaleToCover(source, 2, 2);
        assertEquals(0xFF112233, square.getRGB(0, 0));
        assertEquals(0xFF445566, square.getRGB(1, 1));
    }

    @Test
    void rejectsInvalidInputAndLargeDimensionsBeforeDecoding() throws IOException {
        assertThrows(IOException.class, () -> ImageBackground.readBackground(new ByteArrayInputStream(new byte[4])));
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        ImageIO.write(new BufferedImage(2, 2, BufferedImage.TYPE_INT_RGB), "png", bytes);
        assertEquals(2, ImageBackground.readBackground(new ByteArrayInputStream(bytes.toByteArray())).getWidth());
        bytes.reset();
        ImageIO.write(new BufferedImage(4097, 4097, BufferedImage.TYPE_BYTE_BINARY), "png", bytes);
        IOException error = assertThrows(IOException.class,
                () -> ImageBackground.readBackground(new ByteArrayInputStream(bytes.toByteArray())));
        assertTrue(error.getMessage().contains("megapixels"), error::getMessage);
    }
}
