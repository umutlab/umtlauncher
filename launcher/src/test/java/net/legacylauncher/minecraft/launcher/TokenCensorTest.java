package net.legacylauncher.minecraft.launcher;

import org.junit.jupiter.api.Test;

import static org.junit.jupiter.api.Assertions.assertEquals;

class TokenCensorTest {
    @Test
    void censorsTokenInAnyArgument() {
        assertEquals("--session token:[censored]:uuid --accessToken [censored]",
                MinecraftLauncher.censorToken("--session token:sample-token:uuid --accessToken sample-token", "sample-token"));
        assertEquals("--username a", MinecraftLauncher.censorToken("--username a", "a"));
        assertEquals("--username a", MinecraftLauncher.censorToken("--username a", null));
    }
}
