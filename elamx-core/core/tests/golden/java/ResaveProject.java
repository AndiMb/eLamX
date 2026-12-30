import de.elamx.filesupport.LoadReport;
import de.elamx.filesupport.ProjectXml;
import de.elamx.laminate.eLamXLookup;
import java.io.ByteArrayInputStream;
import java.io.FileInputStream;
import java.io.InputStream;
import java.lang.reflect.Field;
import java.net.URI;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.jar.Manifest;
import org.openide.filesystems.FileSystem;
import org.openide.filesystems.FileUtil;
import org.openide.filesystems.MultiFileSystem;
import org.openide.filesystems.Repository;
import org.openide.filesystems.XMLFileSystem;

/**
 * Loads a project into eLamX and saves it into a file that was empty: all that
 * is in it then was written by eLamX. With "keep" as third argument it saves
 * as the application does, into what the file holds. Needs a file
 * META-INF/services/org.openide.filesystems.Repository with the line
 * "ResaveProject$Layers" on the class path; the application itself is not
 * started, so its registrations are read from the modules here.
 */
public class ResaveProject {

    public static class Layers extends Repository {

        public Layers() throws Exception {
            super(read());
        }

        private static FileSystem read() throws Exception {
            ClassLoader loader = ResaveProject.class.getClassLoader();
            List<URL> layers = new ArrayList<>(Collections.list(loader.getResources("META-INF/generated-layer.xml")));
            for (URL url : Collections.list(loader.getResources("META-INF/MANIFEST.MF"))) {
                try (InputStream in = url.openStream()) {
                    String layer = new Manifest(in).getMainAttributes().getValue("OpenIDE-Module-Layer");
                    if (layer != null) {
                        layers.add(URI.create(url.toString().replace("META-INF/MANIFEST.MF", layer)).toURL());
                    }
                }
            }
            List<FileSystem> systems = new ArrayList<>();
            systems.add(FileUtil.createMemoryFileSystem());
            for (URL layer : layers) {
                systems.add(new XMLFileSystem(layer));
            }
            return new MultiFileSystem(systems.toArray(new FileSystem[0]));
        }
    }

    private static void set(String field, Object value) throws Exception {
        Field f = eLamXLookup.class.getDeclaredField(field);
        f.setAccessible(true);
        f.set(eLamXLookup.getDefault(), value);
    }

    public static void main(String[] args) throws Exception {
        // A project is only collected while a file is open.
        set("fileObject", FileUtil.createMemoryFileSystem().getRoot().createData("project", "elamx"));
        set("notifyDataObject", false);
        new de.elamx.laminate.Installer().restored();
        try (InputStream in = new FileInputStream(args[0])) {
            ProjectXml.load(in);
        }
        System.out.println("report: " + LoadReport.drain());
        String empty = "<?xml version=\"1.0\" encoding=\"UTF-8\"?><elamx><laminates></laminates><materials></materials></elamx>";
        byte[] old = args.length > 2 && args[2].equals("keep") ? Files.readAllBytes(Path.of(args[0])) : empty.getBytes(StandardCharsets.UTF_8);
        byte[] saved = ProjectXml.store(new ByteArrayInputStream(old));
        Files.writeString(Path.of(args[1]), new String(saved, StandardCharsets.UTF_8).replace("\r\n", "\n"));
        System.exit(0);
    }
}
