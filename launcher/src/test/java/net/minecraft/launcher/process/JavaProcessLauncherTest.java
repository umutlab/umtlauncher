package net.minecraft.launcher.process;

import org.junit.jupiter.api.Test;

import static org.junit.jupiter.api.Assertions.assertEquals;

class JavaProcessLauncherTest {
    @Test
    void escapesArgumentFileCharacters() {
        assertEquals("--username", JavaProcessLauncher.escapeArgFile("--username"));
        assertEquals("\"\"", JavaProcessLauncher.escapeArgFile(""));
        assertEquals("\"C:\\\\Oyun Klasoru\"", JavaProcessLauncher.escapeArgFile("C:\\Oyun Klasoru"));
        assertEquals("\"{\\\"a\\\":1}\"", JavaProcessLauncher.escapeArgFile("{\"a\":1}"));
        assertEquals("\"#comment\"", JavaProcessLauncher.escapeArgFile("#comment"));
        assertEquals("\"it's\"", JavaProcessLauncher.escapeArgFile("it's"));
    }
}
