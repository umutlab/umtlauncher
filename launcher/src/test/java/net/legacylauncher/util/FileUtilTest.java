package net.legacylauncher.util;

import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

import java.io.File;
import java.io.IOException;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

class FileUtilTest {
    @TempDir
    File root;

    @Test
    void resolvesNestedPath() throws IOException {
        assertEquals(new File(root, "a/b.dll").getAbsoluteFile(), FileUtil.resolveInside(root, "a/b.dll"));
        assertEquals(new File(root, "b.dll").getAbsoluteFile(), FileUtil.resolveInside(root, "a/../b.dll"));
    }

    @Test
    void rejectsPathsOutsideOfRoot() {
        String absolute = new File(root.getParentFile(), "evil").getAbsolutePath();
        String sibling = "../" + root.getName() + "-evil/file";
        for (String path : new String[]{"../evil", "a/../../evil", absolute, sibling, "", ".", "bad\0name"}) {
            assertThrows(IOException.class, () -> FileUtil.resolveInside(root, path), path);
        }
    }
}
