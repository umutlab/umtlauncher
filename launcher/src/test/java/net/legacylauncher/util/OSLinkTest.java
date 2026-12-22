package net.legacylauncher.util;

import org.junit.jupiter.api.Test;

import java.net.URI;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

class OSLinkTest {
    @Test
    void allowsOnlyWebAndMailLinks() {
        assertTrue(OS.isSafeLink(URI.create("https://example.org")));
        assertTrue(OS.isSafeLink(URI.create("HTTP://example.org")));
        assertTrue(OS.isSafeLink(URI.create("mailto:a@example.org")));
        assertFalse(OS.isSafeLink(URI.create("file:///C:/Windows/System32/calc.exe")));
        assertFalse(OS.isSafeLink(URI.create("ms-settings:about")));
        assertFalse(OS.isSafeLink(URI.create("relative/path")));
        assertFalse(OS.isSafeLink(null));
    }
}
