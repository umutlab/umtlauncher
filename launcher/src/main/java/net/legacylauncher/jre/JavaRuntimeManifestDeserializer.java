package net.legacylauncher.jre;

import com.google.gson.*;
import net.legacylauncher.util.FileUtil;

import java.io.File;
import java.io.IOException;
import java.lang.reflect.Type;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Map;

public class JavaRuntimeManifestDeserializer implements JsonDeserializer<JavaRuntimeManifest> {
    @Override
    public JavaRuntimeManifest deserialize(JsonElement json, Type typeOfT,
                                           JsonDeserializationContext context) throws JsonParseException {
        ArrayList<JavaRuntimeManifest.RuntimeFile> files = new ArrayList<>();
        JsonObject object = json.getAsJsonObject();
        JsonObject filesObj = object.get("files").getAsJsonObject();
        for (Map.Entry<String, JsonElement> fileEntry : filesObj.entrySet()) {
            String path = fileEntry.getKey();
            try {
                if (Arrays.asList(path.split("[/\\\\]")).contains("..")) {
                    throw new IOException("parent directory reference");
                }
                FileUtil.resolveInside(new File("runtime"), path);
            } catch (IOException e) {
                throw new JsonParseException("illegal runtime file path: " + path, e);
            }
            JavaRuntimeManifest.RuntimeFile file = context.deserialize(fileEntry.getValue(),
                    JavaRuntimeManifest.RuntimeFile.class);
            file.setPath(path);
            files.add(file);
        }
        return new JavaRuntimeManifest(files);
    }
}
