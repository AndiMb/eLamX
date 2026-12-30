import de.elamx.coupontests.*;
import de.elamx.micromechanics.PlyThickness;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.*;
import java.util.stream.*;

/** Evaluations of tests and ply thicknesses, random cases, in the format of DumpStrength. */
public class DumpPlyValues {

    static final int CASES = 240;
    static final Random RND = new Random(20270102L);

    static double between(double low, double high) {
        return low + (high - low) * RND.nextDouble();
    }

    static void tests(PrintStream out) {
        for (int i = 0; i < CASES; i++) {
            int n = i % 40 == 0 ? 2 : 3 + (int) Math.exp(between(0.0, Math.log(100.0)));
            double mean = Math.exp(between(Math.log(1.0), Math.log(3000.0)));
            double cv = i % 20 == 1 ? 0.0 : Math.exp(between(Math.log(0.005), Math.log(i % 5 == 0 ? 0.8 : 0.15)));
            // Rounded like measured values; every fourth series is skewed.
            double unit = Math.pow(10.0, Math.floor(Math.log10(mean)) - 3);
            boolean skewed = i % 4 == 0;
            double[] values = IntStream.range(0, n).mapToDouble(k -> {
                double x = RND.nextGaussian();
                double value = mean * (1.0 + cv * (skewed ? x * x : x));
                return Math.max(Math.rint(value / unit), 1.0) * unit;
            }).toArray();
            boolean modified = RND.nextBoolean();
            out.println("case " + modified);
            out.println("values " + CouponValues.toText(values));
            try {
                DumpStrength.raw(out, CouponEvaluation.evaluate(values, "MPa", modified).raw());
            } catch (IllegalArgumentException ex) {
                out.println("error " + ex.getMessage());
            }
        }
    }

    static void plies(PrintStream out) {
        for (int i = 0; i < CASES; i++) {
            double weight = between(20.0, 800.0), fibre = between(1.2, 2.7) * 1.0E-9, matrix = between(0.9, 1.5) * 1.0E-9;
            boolean phi = RND.nextBoolean();
            double value = phi ? between(0.02, 0.95) : between(0.06, 0.98);
            PlyThickness ply = phi ? PlyThickness.fromPhi(weight, value, fibre, matrix)
                    : PlyThickness.fromResinContent(weight, value, fibre, matrix);
            out.println("case " + weight + " " + (phi ? "phi" : "resin_content") + " " + value + " " + fibre + " " + matrix);
            if (!ply.isPossible()) {
                out.println("error \u03c6 above 90.7 %");
                continue;
            }
            out.println("q ply.areal_weight " + ply.arealWeight());
            out.println("q ply.resin_content " + ply.resinContent());
            out.println("q ply.phi " + ply.phi());
            out.println("q ply.thickness " + ply.thickness());
            out.println("q ply.density " + ply.density());
            if (ply.phi() > PlyThickness.PHI_HIGH) {
                out.println("note \u03c6 above 75 %");
            }
            out.println("note Calculated without voids");
        }
    }

    interface Writer {

        void write(PrintStream out);
    }

    static void file(Path folder, String name, Writer writer) throws Exception {
        try (PrintStream out = new PrintStream(Files.newOutputStream(folder.resolve(name)), false, StandardCharsets.UTF_8)) {
            writer.write(out);
        }
    }

    public static void main(String[] args) throws Exception {
        System.setProperty("line.separator", "\n");
        Locale.setDefault(Locale.ENGLISH);
        file(Path.of(args[0]), "coupon_java.txt", DumpPlyValues::tests);
        file(Path.of(args[0]), "ply_java.txt", DumpPlyValues::plies);
    }
}
