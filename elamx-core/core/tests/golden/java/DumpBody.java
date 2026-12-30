import de.elamx.laminate.Laminat;
import de.elamx.laminatfailurebody.PlyFailureCriterion;
import java.awt.Color;
import java.io.PrintStream;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.ArrayList;

/**
 * The failure body of laminates with two criteria and load levels, the random laminates of DumpStrength. A line per
 * kind (0 first ply, 1 final) with the load factors of all directions and the ply that governs each.
 */
public class DumpBody {

    static final int CASES = 80;

    public static void main(String[] args) throws Exception {
        try (PrintStream out = new PrintStream(Path.of(args[0], "body_java.txt").toFile(), StandardCharsets.UTF_8)) {
            for (int i = 0; i < CASES; i++) {
                Laminat laminate = DumpStrength.laminate(false);
                out.print("case " + i + "\nlaminate " + DumpStrength.text(laminate) + "\n");
                for (int kind = 0; kind < 2; kind++) {
                    out.print("body " + kind + " " + body(laminate, kind) + "\n");
                }
            }
        }
        System.exit(0);
    }

    static String body(Laminat laminate, int kind) throws ReflectiveOperationException {
        ArrayList<Color> colors = new ArrayList<>();
        laminate.getLayers().forEach(layer -> colors.add(Color.RED));
        Method method = PlyFailureCriterion.class.getDeclaredMethod("getPointInformation");
        method.setAccessible(true);
        double[][][] points;
        try {
            points = (double[][][]) method.invoke(new PlyFailureCriterion(laminate, colors, kind, 4));
        } catch (InvocationTargetException ex) {
            if (!(ex.getCause() instanceof ArithmeticException)) {
                throw ex;
            }
            return "refused";
        }
        StringBuilder s = new StringBuilder();
        for (double[][] row : points) {
            for (double[] p : row) {
                s.append(s.isEmpty() ? "" : " ").append(p[3] < 0 ? "open" : Math.sqrt(p[0] * p[0] + p[1] * p[1] + p[2] * p[2]) + "," + (int) p[3]);
            }
        }
        return s.toString();
    }
}
