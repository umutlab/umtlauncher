package net.legacylauncher.user.minecraft.strategy.rqnpr;

public class InvalidStatusCodeException extends InvalidResponseException {
    private final int statusCode;

    public InvalidStatusCodeException(int statusCode, String response) {
        super(response, "HTTP " + statusCode);
        this.statusCode = statusCode;
    }

    public int getStatusCode() {
        return statusCode;
    }
}
