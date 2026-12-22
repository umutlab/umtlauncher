package net.legacylauncher.downloader;

import org.junit.jupiter.api.Test;

import java.io.IOException;
import java.net.URL;

import static org.junit.jupiter.api.Assertions.*;

class DownloaderTaskTest {
    @Test
    void resolvesRedirects() throws IOException {
        URL current = new URL("https://example.org/a/file.jar");
        assertEquals("https://example.org/b.jar", DownloaderTask.resolveRedirect(current, "/b.jar").toString());
        assertEquals("https://cdn.example.org/b.jar",
                DownloaderTask.resolveRedirect(current, "https://cdn.example.org/b.jar").toString());
        assertEquals("https://example.org/b.jar",
                DownloaderTask.resolveRedirect(new URL("http://example.org/a"), "https://example.org/b.jar").toString());
    }

    @Test
    void rejectsUnsafeRedirects() throws IOException {
        URL current = new URL("https://example.org/a/file.jar");
        for (String location : new String[]{null, "", "http://example.org/b.jar", "file:///c:/b.jar"}) {
            assertThrows(IOException.class, () -> DownloaderTask.resolveRedirect(current, location));
        }
    }

    @Test
    void detectsHtmlWithCharset() {
        assertTrue(DownloaderTask.isHTMLContentType("text/html"));
        assertTrue(DownloaderTask.isHTMLContentType("Text/HTML; charset=utf-8"));
        assertFalse(DownloaderTask.isHTMLContentType("application/java-archive"));
        assertFalse(DownloaderTask.isHTMLContentType(null));
    }
}
