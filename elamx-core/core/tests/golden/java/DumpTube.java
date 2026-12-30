import de.elamx.clt.*;
import de.elamx.clt.pressurevessel.*;
import de.elamx.core.*;
import de.elamx.laminate.*;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.*;

/** Tubes under all loads, random cases with all their raw data, in the format of DumpStrength. */
public class DumpTube {

    static final int CASES = 240;
    static final Random RND = new Random(20270101L);

    static double between(double low, double high) {
        return low + (high - low) * RND.nextDouble();
    }

    static boolean chance(double p) {
        return RND.nextDouble() < p;
    }

    public static void main(String[] args) throws Exception {
        System.setProperty("line.separator", "\n");
        Locale.setDefault(Locale.ENGLISH);
        try (PrintStream out = new PrintStream(Files.newOutputStream(Path.of(args[0]).resolve("tube_java.txt")), false, StandardCharsets.UTF_8)) {
            for (int i = 0; i < CASES; i++) {
                Laminat l = DumpStrength.laminate(false);
                CLT_Laminate clt = new CLT_Laminate(l);
                double t = clt.getTges();
                PressureVesselInput input = new PressureVesselInput();
                input.setRadius(t * (i % 24 == 0 ? between(0.2, 0.9) : Math.exp(between(Math.log(8.0), Math.log(150.0)))));
                input.setRadiusType(1 << RND.nextInt(3));
                double r = input.getMeanRadius(t);
                input.setPressure(chance(0.3) ? 0.0 : between(-0.5, 0.5) * t / r);
                TubeInput tube = input.getTube();
                double area = 2.0 * Math.PI * r;
                if (chance(0.7)) {
                    tube.set(TubeQuantity.AXIAL_FORCE, between(-100, 50) * t * area);
                }
                if (chance(0.5)) {
                    tube.set(TubeQuantity.BENDING_MOMENT, between(-50, 50) * t * area * r);
                }
                if (chance(0.5)) {
                    tube.set(TubeQuantity.TORQUE, between(-50, 50) * t * area * r);
                }
                if (chance(0.9)) {
                    tube.set(TubeQuantity.LENGTH, Math.abs(r) * between(0.5, 20.0));
                }
                tube.setEndCaps(chance(0.7));
                StringBuilder s = new StringBuilder("case " + input.getPressure() + " " + input.getRadius() + " " + input.getRadiusType() + " " + tube.isEndCaps());
                out.println(s);
                s.setLength(0);
                s.append("input");
                for (TubeQuantity q : TubeQuantity.values()) {
                    if (tube.isGiven(q)) {
                        s.append(' ').append(q.getTag()).append('=').append(tube.get(q));
                    }
                }
                out.println(s);
                out.println("laminate " + DumpStrength.text(l));
                DumpStrength.run(out, () -> Tube.calc(clt, input).raw());
            }
        }
    }
}
