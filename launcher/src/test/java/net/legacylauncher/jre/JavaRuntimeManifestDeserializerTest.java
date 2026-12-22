package net.legacylauncher.jre;

import com.google.gson.JsonParseException;
import org.junit.jupiter.api.Test;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

class JavaRuntimeManifestDeserializerTest {
    private static JavaRuntimeManifest parse(String... paths) {
        StringBuilder json = new StringBuilder("{\"files\":{");
        for (int i = 0; i < paths.length; i++) {
            json.append(i == 0 ? "" : ",").append('"').append(paths[i])
                    .append("\":{\"type\":\"file\",\"downloads\":{\"raw\":{\"size\":").append(100 * (i + 1)).append("}}}");
        }
        return JavaRuntimeManifest.getGson().fromJson(json + "}}", JavaRuntimeManifest.class);
    }

    @Test
    void sumsFileSizes() {
        assertEquals(300, parse("bin/java.exe", "lib/modules").countBytes());
    }

    @Test
    void rejectsPathTraversal() {
        assertThrows(JsonParseException.class, () -> parse("../../evil.exe"));
        assertThrows(JsonParseException.class, () -> parse("../runtime/evil.exe"));
    }
}
