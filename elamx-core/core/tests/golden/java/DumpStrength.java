import de.elamx.clt.*;
import de.elamx.clt.springin.*;
import de.elamx.core.*;
import de.elamx.laminate.*;
import de.elamx.laminate.failure.Criterion;
import java.io.IOException;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.*;
import org.openide.filesystems.FileObject;
import org.openide.filesystems.FileUtil;

/**
 * Strength with two criteria and load levels, shear between the plies and unfolding of corners, random cases with all
 * their raw data. In the format of DumpDetails, the plies with their criteria:
 * {@code kind:angle:thickness:criterion:level:criterion2:level2}.
 */
public class DumpStrength {

    static final int CASES = 240;
    static final Random RND = new Random(20261231L);
    static final double[] ANGLES = {0.0, 45.0, -45.0, 90.0, 0.0, 45.0, -45.0, 90.0, 30.0, -60.0, 17.5};
    static final String[] CRITERIA = {"addFailureCriteria.MaxStress", "failure.Puck", "addFailureCriteria.TsaiWu", "addFailureCriteria.TsaiHill",
        "addFailureCriteria.Hashin", "addFailureCriteria.Hoffman"};
    static final double[] LEVELS = {1.0, 1.0, 2.0 / 3.0, 0.6, 1.5};

    static double between(double low, double high) {
        return low + (high - low) * RND.nextDouble();
    }

    static boolean chance(double p) {
        return RND.nextDouble() < p;
    }

    static DefaultMaterial material(int kind) {
        // Two unidirectional ones, a fabric, one without anything beyond the plane.
        double[][] v = {{141000, 9340, 0.35, 4500, 1.7e-9, 4500, 3000}, {181000, 10300, 0.28, 7170, 1.6e-9, 7170, 3433},
            {54000, 53000, 0.045, 3500, 1.5e-9, 2900, 2700}, {140000, 9000, 0.3, 4600, 1.5e-9, 0, 0}};
        double[] p = v[kind];
        DefaultMaterial m = new DefaultMaterial("m" + kind, "Mat" + kind, p[0], p[1], p[2], p[3], p[4], false);
        m.setG13(p[5]);
        m.setG23(p[6]);
        m.setAlphaTPar(-3.0e-7);
        m.setAlphaTNor(kind == 2 ? 3.0e-6 : 3.0e-5);
        m.setBetaNor(1.0e-3);
        m.setRParTen(1500.5);
        m.setRParCom(900.25);
        m.setRNorTen(kind == 2 ? 600.0 : 41.5);
        m.setRNorCom(kind == 2 ? 500.0 : 186.0);
        m.setRShear(83.0);
        String[] names = {"failure.Puck.pspd", "failure.Puck.pspz", "failure.Puck.a0", "failure.Puck.lambda_min", "addFailureCriteria.TsaiWu.f12star"};
        double[] values = {0.27, 0.3, 0.5, 0.5, -0.5};
        for (int i = 0; i < names.length; i++) {
            m.putAdditionalValue("de.elamx.laminate." + names[i], values[i]);
        }
        if (kind < 3) {
            m.putAdditionalValue(Interlaminar.R13, 90.0 - 10 * kind);
            m.putAdditionalValue(Interlaminar.R23, 40.0 + 7 * kind);
            m.putAdditionalValue(Interlaminar.R33T, 45.0 - 5 * kind);
        }
        return m;
    }

    static Criterion criterion(String name) {
        try {
            FileObject file = FileUtil.createMemoryFileSystem().getRoot().createData(name.substring(name.lastIndexOf('.') + 1), "instance");
            for (String color : new String[]{"color.r", "color.g", "color.b"}) {
                file.setAttribute(color, "0.5");
            }
            return (Criterion) Class.forName("de.elamx.laminate." + name).getConstructor(FileObject.class).newInstance(file);
        } catch (IOException | ReflectiveOperationException ex) {
            throw new IllegalStateException(ex);
        }
    }

    static final Criterion[] INSTANCES = Arrays.stream(CRITERIA).map(DumpStrength::criterion).toArray(Criterion[]::new);
    static final DefaultMaterial[] MATERIALS = {material(0), material(1), material(2), material(3)};

    static String text(Laminat l) {
        StringBuilder s = new StringBuilder();
        s.append(l.isSymmetric()).append(' ').append(l.isWithMiddleLayer()).append(' ').append(l.isInvertZ()).append(' ').append(l.getOffset());
        for (Layer d : l.getOriginalLayers()) {
            s.append(' ').append(d.getMaterial().getName().substring(3)).append(':').append(d.getAngle()).append(':').append(d.getThickness());
            s.append(':').append(d.getCriterion().getClass().getName()).append(':').append(d.getCriterionLevel()).append(':');
            s.append(d.getSecondCriterion() == null ? "-" : d.getSecondCriterion().getClass().getName()).append(':').append(d.getSecondCriterionLevel());
        }
        return s.toString();
    }

    /** @param known only materials with all values */
    static Laminat laminate(boolean known) {
        Laminat l = new Laminat(UUID.randomUUID().toString(), "Lam", false);
        List<DataLayer> layers = new ArrayList<>();
        int n = 1 + RND.nextInt(8);
        int kind = chance(0.6) ? RND.nextInt(known ? 3 : 4) : -1;
        for (int i = 0; i < n; i++) {
            DataLayer layer = new DataLayer(UUID.randomUUID().toString(), "L", MATERIALS[kind >= 0 ? kind : RND.nextInt(known ? 3 : 4)],
                    ANGLES[RND.nextInt(ANGLES.length)], 0.1 + 0.05 * RND.nextInt(5), INSTANCES[RND.nextInt(INSTANCES.length)]);
            layer.setCriterionLevel(LEVELS[RND.nextInt(LEVELS.length)]);
            if (chance(0.6)) {
                layer.setSecondCriterion(INSTANCES[RND.nextInt(INSTANCES.length)]);
                layer.setSecondCriterionLevel(LEVELS[RND.nextInt(LEVELS.length)]);
            }
            layers.add(layer);
        }
        l.addLayers(layers);
        l.setSymmetric(RND.nextBoolean());
        l.setWithMiddleLayer(l.isSymmetric() && n > 1 && RND.nextBoolean());
        l.setInvertZ(chance(0.3));
        if (chance(0.3)) {
            l.setOffset(between(-1.0, 1.0));
        }
        return l;
    }

    static void raw(PrintStream out, RawResult raw) {
        for (RawQuantity q : raw.quantities()) {
            StringBuilder s = new StringBuilder("q ").append(q.id());
            double[][] v = q.values();
            for (int i = 0; i < v.length; i++) {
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

    static void strengths(PrintStream out) {
        for (int i = 0; i < CASES; i++) {
            Laminat l = laminate(false);
            CLT_Laminate clt = new CLT_Laminate(l);
            double[] load = new double[6];
            double[] strain = new double[6];
            boolean[] useStrain = new boolean[6];
            for (int k = 0; k < 6; k++) {
                load[k] = chance(0.4) ? 0.0 : k < 3 ? between(-300, 300) : between(-40, 40);
                useStrain[k] = chance(0.1);
                strain[k] = useStrain[k] ? between(-0.002, 0.002) : 0.0;
            }
            boolean keep = RND.nextBoolean();
            Loads loads = new Loads();
            loads.setN_x(load[0]);
            loads.setN_y(load[1]);
            loads.setN_xy(load[2]);
            loads.setM_x(load[3]);
            loads.setM_y(load[4]);
            loads.setM_xy(load[5]);
            loads.setDeltaT(chance(0.5) ? between(-250, 50) : 0.0);
            loads.setDeltaH(chance(0.2) ? between(0, 1) : 0.0);
            Strains strains = new Strains();
            strains.setEpsilon_x(strain[0]);
            strains.setEpsilon_y(strain[1]);
            strains.setGamma_xy(strain[2]);
            strains.setKappa_x(strain[3]);
            strains.setKappa_y(strain[4]);
            strains.setKappa_xy(strain[5]);
            StringBuilder s = new StringBuilder("case " + keep + " " + loads.getDeltaT() + " " + loads.getDeltaH());
            for (int k = 0; k < 6; k++) {
                s.append(' ').append(useStrain[k] ? "strain" : "load").append(' ').append(useStrain[k] ? strain[k] : load[k]);
            }
            out.println(s);
            out.println("laminate " + text(l));
            run(out, () -> {
                CLT_Calculator.determineValues(clt, loads, strains, useStrain);
                return StrengthCheck.of(CLT_Calculator.getLayerResults(clt, loads, strains, useStrain, keep, true)).toRaw(keep);
            });
        }
    }

    static void shear(PrintStream out) {
        for (int i = 0; i < CASES; i++) {
            Laminat l = laminate(i % 5 != 0);
            double qx = i % 10 == 1 ? 0.0 : between(-50, 50);
            double qy = i % 10 < 3 ? 0.0 : between(-50, 50);
            out.println("case " + qx + " " + qy);
            out.println("laminate " + text(l));
            run(out, () -> InterlaminarShear.calc(new CLT_Laminate(l), qx, qy).raw());
        }
    }

    static void corners(PrintStream out) {
        for (int i = 0; i < CASES; i++) {
            Laminat l = laminate(i % 5 != 0);
            CLT_Laminate clt = new CLT_Laminate(l);
            SpringInInput input = new SpringInInput();
            input.setRadius(clt.getTges() * (i % 12 == 0 ? between(0.1, 0.5) : between(0.6, 12)));
            input.setOpeningMoment(i % 12 == 1 ? 0.0 : i % 12 == 2 ? -between(1, 200) : between(1, 200));
            input.setZeroDegAsCircumDir(RND.nextBoolean());
            out.println("case " + input.getRadius() + " " + input.getOpeningMoment() + " " + input.isZeroDegAsCircumDir());
            out.println("laminate " + text(l));
            run(out, () -> CornerUnfolding.calc(clt, input).raw());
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
        file(folder, "strength_java.txt", DumpStrength::strengths);
        file(folder, "interlaminar_java.txt", DumpStrength::shear);
        file(folder, "corner_java.txt", DumpStrength::corners);
    }
}
