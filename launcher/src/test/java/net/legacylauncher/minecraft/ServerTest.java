package net.legacylauncher.minecraft;

import org.junit.jupiter.api.Test;

import static org.junit.jupiter.api.Assertions.assertEquals;

class ServerTest {
    @Test
    void parsesAddresses() {
        check("example.org", "example.org", 25565);
        check("example.org:1234", "example.org", 1234);
        check("::1", "[::1]", 25565);
        check("[::1]", "[::1]", 25565);
        check("[::1]:1234", "[::1]", 1234);
    }

    private static void check(String input, String address, int port) {
        Server server = new Server();
        server.setFullAddress(input);
        assertEquals(address, server.getAddress(), input);
        assertEquals(port, server.getPort(), input);
    }
}
