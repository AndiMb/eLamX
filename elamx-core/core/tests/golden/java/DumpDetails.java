import de.elamx.clt.CLT_Laminate;
import de.elamx.clt.cutout.*;
import de.elamx.core.*;
import de.elamx.joints.*;
import de.elamx.laminate.*;
import de.elamx.laminate.failure.Criterion;
import de.elamx.profile.*;
import java.io.IOException;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.*;
import org.openide.filesystems.FileObject;
import org.openide.filesystems.FileUtil;

/**
 * Notched strength, joints and profiles, random cases with all their raw data. One file per calculation:
 * {@code case kind}, {@code laminate ...}, {@code input tag=value ...}, {@code q id values ...}, {@code note text}, {@code error text}.
 */
public class DumpDetails {

    static final int CASES = 240;
    static final Random RND = new Random(20261230L);
    static final double[] ANGLES = {0.0, 45.0, -45.0, 90.0, 0.0, 45.0, -45.0, 90.0, 30.0, -60.0, 17.5};

    static double between(double low, double high) {
        return low + (high - low) * RND.nextDouble();
    }

    static boolean chance(double p) {
        return RND.nextDouble() < p;
    }

    static DefaultMaterial material(int kind) {
        // Unidirectional, fabric, isotropic, unidirectional without strengths.
        double[][] v = {{141000, 9340, 0.35, 4500, 1.7e-9}, {54000, 53000, 0.045, 3500, 1.5e-9},
            {70000, 70000, 0.3, 70000 / 2.6, 2.7e-9}, {181000, 10300, 0.28, 7170, 1.6e-9}};
        double[] p = v[kind];
        DefaultMaterial m = new DefaultMaterial("m" + kind, "Mat" + kind, p[0], p[1], p[2], p[3], p[4], false);
        if (kind < 3) {
            m.setRParTen(1500.5);
            m.setRParCom(900.25);
            m.setRNorTen(41.5);
            m.setRNorCom(186.0);
            m.setRShear(83.0);
        }
        return m;
    }

    static Criterion criterion(String name) {
        try {
            FileObject file = FileUtil.createMemoryFileSystem().getRoot().createData(name.substring(name.lastIndexOf('.') + 1), "instance");
            for (String color : new String[]{"color.r", "color.g", "color.b"}) {
                file.setAttribute(color, "0.5");
            }
            return (Criterion) Class.forName(name).getConstructor(FileObject.class).newInstance(file);
        } catch (IOException | ReflectiveOperationException ex) {
            throw new IllegalStateException(ex);
        }
    }

    static final Criterion CRITERION = criterion("de.elamx.laminate.addFailureCriteria.MaxStress");
    static final DefaultMaterial[] MATERIALS = {material(0), material(1), material(2), material(3)};

    /** symmetric middle invert offset kind:angle:thickness ... */
    static String text(Laminat l) {
        StringBuilder s = new StringBuilder();
        s.append(l.isSymmetric()).append(' ').append(l.isWithMiddleLayer()).append(' ').append(l.isInvertZ()).append(' ').append(l.getOffset());
        for (Layer d : l.getOriginalLayers()) {
            s.append(' ').append(d.getMaterial().getName().substring(3)).append(':').append(d.getAngle()).append(':').append(d.getThickness());
        }
        return s.toString();
    }

    static Laminat laminate(boolean symmetric) {
        Laminat l = new Laminat(UUID.randomUUID().toString(), "Lam", false);
        List<DataLayer> layers = new ArrayList<>();
        int n = 1 + RND.nextInt(6);
        int kind = chance(0.7) ? RND.nextInt(2) : -1;
        for (int i = 0; i < n; i++) {
            int k = kind >= 0 ? kind : RND.nextInt(4);
            layers.add(new DataLayer(UUID.randomUUID().toString(), "L", MATERIALS[k], ANGLES[RND.nextInt(ANGLES.length)], 0.1 + 0.05 * RND.nextInt(5), CRITERION));
        }
        l.addLayers(layers);
        l.setSymmetric(symmetric);
        l.setWithMiddleLayer(symmetric && n > 1 && RND.nextBoolean());
        return l;
    }

    static <Q extends Enum<Q> & InputQuantity> String input(QuantityInput<Q> input) {
        StringBuilder s = new StringBuilder("input");
        for (Q q : input.getQuantities()) {
            if (input.isGiven(q)) {
                s.append(' ').append(q.getTag()).append('=').append(input.get(q));
            }
        }
        return s.toString();
    }

    static void raw(PrintStream out, RawResult raw) {
        for (RawQuantity q : raw.quantities()) {
            StringBuilder s = new StringBuilder("q ").append(q.id());
            double[][] v = q.values();
            for (int i = 0; i < v.length; i++) {
                // The curves are smooth; every tenth point shows them.
                if (v.length <= 40 || i % 10 == 0) {
                    for (double value : v[i]) {
                        s.append(' ').append(value);
                    }
                }
            }
            out.println(s);
        }
        raw.notes().forEach(n -> out.println("note " + n));
    }

    interface Calculation {

        RawResult run();
    }

    static void run(PrintStream out, Calculation calculation) {
        try {
            raw(out, calculation.run());
        } catch (ArithmeticException ex) {
            out.println("error " + ex.getMessage());
        }
    }

    static void notches(PrintStream out) {
        for (int i = 0; i < CASES; i++) {
            Laminat l = laminate(true);
            CLT_Laminate clt = new CLT_Laminate(l);
            double diameter = between(1.0, 40.0);
            double load = i % 12 == 0 ? 0.0 : between(-500, 500);
            CutoutInput input = new CutoutInput(new CircularCutoutGeometry("c", diameter), load, 0, 0, 0, 0, 0, 25);
            NotchInput notch = input.getNotch();
            notch.setMethod(RND.nextBoolean() ? NotchInput.Method.PSC : NotchInput.Method.ASC);
            notch.set(NotchQuantity.STRENGTH, between(100, 1500));
            if (chance(0.5)) {
                notch.set(NotchQuantity.DISTANCE, between(0.2, 8));
            }
            if (chance(0.6)) {
                notch.set(NotchQuantity.WIDTH, diameter * between(1.2, 10));
            }
            out.println("case " + notch.getMethod().getKey() + " " + diameter + " " + load);
            out.println("laminate " + text(l));
            out.println(input(notch));
            run(out, () -> NotchStrength.calc(clt, input).raw());
            double measured = NotchStrength.calc(clt, input).strength() * between(0.9, 1.1);
            try {
                out.println("calibrated " + measured + " " + NotchStrength.calibrateDistance(clt, input, measured));
            } catch (ArithmeticException ex) {
                out.println("calibrated " + measured + " error " + ex.getMessage());
            }
            for (boolean compression : new boolean[]{false, true}) {
                try {
                    out.println("failure " + compression + " " + NotchStrength.getFirstPlyFailureStress(clt, compression));
                } catch (ArithmeticException ex) {
                    out.println("failure " + compression + " error " + ex.getMessage());
                }
            }
        }
    }

    static void bolts(PrintStream out) {
        for (int i = 0; i < CASES; i++) {
            Laminat l = laminate(chance(0.8));
            Laminat other = laminate(chance(0.8));
            BoltedJointInput input = new BoltedJointInput();
            double d = between(2, 10);
            input.set(BoltQuantity.LOAD, (chance(0.8) ? 1 : -1) * between(100, 20000));
            input.set(BoltQuantity.DIAMETER, d);
            input.set(BoltQuantity.PITCH_WIDTH, d * between(1.5, 10));
            input.set(BoltQuantity.EDGE_DISTANCE, d * between(1.0, 8));
            input.set(BoltQuantity.PITCH_LENGTH, d * between(2, 8));
            input.set(BoltQuantity.PARTNER_E, between(10000, 210000));
            input.set(BoltQuantity.PARTNER_T, between(0.5, 6));
            input.set(BoltQuantity.BOLT_E, between(70000, 210000));
            input.set(BoltQuantity.RELIEF_C, between(0, 1));
            BoltQuantity[] allowables = {BoltQuantity.ALLOW_BOLT_SHEAR, BoltQuantity.ALLOW_TENSION, BoltQuantity.ALLOW_BEARING, BoltQuantity.ALLOW_SHEAROUT};
            for (BoltQuantity allowable : allowables) {
                if (chance(0.8)) {
                    input.set(allowable, between(50, 900));
                }
            }
            input.setBolts(1 + RND.nextInt(10));
            input.setShearPlanes(1 + RND.nextInt(2));
            input.setFastener(BoltedJointInput.Fastener.values()[RND.nextInt(3)]);
            int partner = RND.nextInt(3);
            input.setPartnerPlate(partner == 0);
            out.println("case " + new String[]{"plate", "other", "same"}[partner] + " " + input.getBolts() + " " + input.getShearPlanes() + " " + input.getFastener().getKey());
            out.println("laminate " + text(l));
            out.println("partner " + text(other));
            out.println(input(input));
            CLT_Laminate clt = new CLT_Laminate(l);
            CLT_Laminate second = partner == 0 ? null : partner == 1 ? new CLT_Laminate(other) : clt;
            String error = BoltedJoint.getInputError(input);
            if (error != null) {
                out.println("error " + error);
            } else {
                run(out, () -> BoltedJoint.calc(clt, second, input).raw());
            }
        }
    }

    static void bonds(PrintStream out) {
        for (int i = 0; i < CASES; i++) {
            Laminat l = laminate(chance(0.85));
            Laminat other = laminate(chance(0.85));
            BondedJointInput input = new BondedJointInput();
            input.setType(RND.nextBoolean() ? BondedJointInput.Type.SINGLE : BondedJointInput.Type.DOUBLE);
            input.set(BondQuantity.LOAD, i % 20 == 0 ? -100 : between(1, 1000));
            input.set(BondQuantity.OVERLAP, between(2, 120));
            input.set(BondQuantity.BOND_THICKNESS, between(0.02, 2));
            if (chance(0.95)) {
                input.set(BondQuantity.ADHESIVE_E, between(500, 6000));
            }
            input.set(BondQuantity.ADHESIVE_G, between(200, 2500));
            if (chance(0.8)) {
                input.set(BondQuantity.ALLOW_SHEAR, between(10, 60));
            }
            if (chance(0.8)) {
                input.set(BondQuantity.ALLOW_PEEL, between(5, 50));
            }
            boolean same = chance(0.4);
            out.println("case " + (same ? "same" : "other") + " " + input.getType().getKey());
            out.println("laminate " + text(l));
            out.println("partner " + text(other));
            out.println(input(input));
            CLT_Laminate clt = new CLT_Laminate(l);
            String error = BondedJoint.getInputError(clt, input);
            if (error != null) {
                out.println("error " + error);
            } else {
                run(out, () -> BondedJoint.calc(clt, same ? clt : new CLT_Laminate(other), input).raw());
            }
        }
    }

    static void profiles(PrintStream out) {
        for (int i = 0; i < CASES; i++) {
            Laminat l = laminate(chance(0.95));
            Laminat other = laminate(chance(0.95));
            ProfileInput input = new ProfileInput();
            input.setShape(ProfileShape.values()[i % ProfileShape.values().length]);
            input.set(ProfileQuantity.WEB_HEIGHT, between(5, 100));
            input.set(ProfileQuantity.FLANGE_WIDTH_TOP, between(5, 80));
            input.set(ProfileQuantity.FLANGE_WIDTH_BOTTOM, between(5, 80));
            input.set(ProfileQuantity.LENGTH, between(50, 2000));
            input.set(ProfileQuantity.FIXITY, between(0.25, 4));
            if (chance(0.7)) {
                input.set(ProfileQuantity.FORCE_N, between(-20000, 10000));
            }
            if (chance(0.5)) {
                input.set(ProfileQuantity.MOMENT_Y, between(-1e5, 1e5));
            }
            if (chance(0.4)) {
                input.set(ProfileQuantity.MOMENT_Z, between(-1e5, 1e5));
            }
            if (chance(0.4)) {
                input.set(ProfileQuantity.TORQUE, between(-1e4, 1e4));
            }
            boolean same = chance(0.4);
            out.println("case " + (same ? "same" : "other") + " " + input.getShape().getKey());
            out.println("laminate " + text(l));
            out.println("partner " + text(other));
            out.println(input(input));
            CLT_Laminate clt = new CLT_Laminate(l);
            run(out, () -> Profile.calc(clt, same ? clt : new CLT_Laminate(other), input).raw());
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
        Path folder = Path.of(args[0]);
        file(folder, "notch_java.txt", DumpDetails::notches);
        file(folder, "bolted_joint_java.txt", DumpDetails::bolts);
        file(folder, "bonded_joint_java.txt", DumpDetails::bonds);
        file(folder, "profile_java.txt", DumpDetails::profiles);
    }
}
