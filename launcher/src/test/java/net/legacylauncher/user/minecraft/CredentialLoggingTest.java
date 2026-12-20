package net.legacylauncher.user.minecraft;

import net.legacylauncher.user.minecraft.strategy.mcsauth.MinecraftServicesToken;
import net.legacylauncher.user.minecraft.strategy.oareq.MicrosoftOAuthExchangeCode;
import net.legacylauncher.user.minecraft.strategy.oatoken.MicrosoftOAuthToken;
import net.legacylauncher.user.minecraft.strategy.rqnpr.InvalidResponseException;
import net.legacylauncher.user.minecraft.strategy.rqnpr.InvalidStatusCodeException;
import net.legacylauncher.user.minecraft.strategy.xb.XboxServiceAuthenticationResponse;
import org.junit.jupiter.api.Test;

import java.net.URI;

import static org.junit.jupiter.api.Assertions.assertFalse;

class CredentialLoggingTest {
    @Test
    void diagnosticStringsOmitCredentials() {
        String secret = "sample-credential";
        Object[] values = {
                new MicrosoftOAuthExchangeCode(secret, URI.create("https://example.org")),
                new MicrosoftOAuthToken(secret, secret, 300),
                new XboxServiceAuthenticationResponse(secret, secret),
                new MinecraftServicesToken(secret, 300),
                new InvalidResponseException(secret),
                new InvalidResponseException(secret, new IllegalArgumentException()),
                new InvalidStatusCodeException(401, secret)
        };
        for (Object value : values) {
            assertFalse(value.toString().contains(secret), value.getClass().getSimpleName());
        }
    }
}
