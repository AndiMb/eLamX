import de.elamx.clt.CLT_Calculator;
import de.elamx.clt.CLT_Laminate;
import de.elamx.clt.CLT_LastPlyFailureResult;
import de.elamx.clt.CLT_LayerResult;
import de.elamx.clt.Loads;
import de.elamx.clt.Strains;
import de.elamx.laminate.DataLayer;
import de.elamx.laminate.DefaultMaterial;
import de.elamx.laminate.Laminat;
import de.elamx.laminate.StressStrainState;
import de.elamx.laminate.failure.Criterion;
import de.elamx.laminate.failure.ReserveFactor;
import de.elamx.laminatfailurebody.PlyFailureCriterion;
import java.awt.Color;
import java.io.PrintStream;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.MissingResourceException;
import java.util.Random;
import java.util.ResourceBundle;
import java.util.TreeSet;
import org.openide.filesystems.FileObject;
import org.openide.filesystems.FileUtil;

/**
 * Prints what eLamX computes and its batch mode does not print: single
 * criteria, load factors beside a constant part, last ply failure and ply
 * results with constant temperature and moisture, and the failure body.
 *
 * Usage: Dump [states per material] [seed]. See ../README.md.
 */
public class Dump {

    static final String P = "de.elamx.laminate.addFailureCriteria";
    static final String[] CRITERIA = {
        "de.elamx.laminate.failure.Puck",
        P + ".MaxStress", P + ".MaxStrain", P + ".TsaiHill", P + ".TsaiWu", P + ".Hashin", P + ".Christensen",
        P + ".Edge", P + ".FibreFailure", P + ".FMC", P + ".Hoffman", P + ".Mayes", P + ".Rotem", P + ".Sun", P + ".ZTL",
        P + "Abaqus.AbaqusTsaiWu", P + "Abaqus.AbaqusAzziTsaiHill",
        P + "Autodesk.AutodeskTsaiWu", P + "Autodesk.AutodeskHashin",
        P + "LSDYNA.LSDYNAChangChang", P + "LSDYNA.LSDYNATsaiWu", P + "LSDYNA.LSDYNADaimlerCamanho", P + "LSDYNA.LSDYNADaimlerPinho",
        P + "Ansys.AnsysHashin", P + "Ansys.AnsysLaRC03",
        P + "Metal.vonMises", P + "Metal.Tresca"};

    static final PrintStream OUT = new PrintStream(System.out, false, StandardCharsets.UTF_8);
    static Random random;

    public static void main(String[] args) throws Exception {
        Locale.setDefault(Locale.ENGLISH);
        int states = args.length > 0 ? Integer.parseInt(args[0]) : 60;
        random = new Random(args.length > 1 ? Long.parseLong(args[1]) : 1);

        List<Criterion> criteria = new ArrayList<>();
        for (String name : CRITERIA) {
            criteria.add(criterion(name));
        }
        List<DefaultMaterial> materials = new ArrayList<>();
        for (int i = 0; i < 5; i++) {
            materials.add(material(i));
        }

        for (int m = 0; m < materials.size(); m++) {
            single(criteria, materials.get(m), m, states);
        }
        laminates(criteria, materials);
        OUT.flush();
    }

    static Criterion criterion(String name) throws Exception {
        FileObject file = FileUtil.createMemoryFileSystem().getRoot().createData("c");
        file.setAttribute("displayName", name);
        file.setAttribute("description", name);
        for (String c : new String[]{"r", "g", "b"}) {
            file.setAttribute("color." + c, "1");
        }
        return (Criterion) Class.forName(name).getConstructor(FileObject.class).newInstance(file);
    }

    static double between(double low, double high) {
        return low + (high - low) * random.nextDouble();
    }

    /** 0 with defaults, 1 to 3 random, 4 isotropic. */
    static DefaultMaterial material(int i) {
        double epar = i == 0 ? 141000 : between(30000, 300000);
        double enor = i == 0 ? 9340 : i == 4 ? epar : between(3000, 20000);
        double nue = i == 0 ? 0.35 : between(0.2, 0.4);
        double g = i == 0 ? 4500 : i == 4 ? epar / (2 * (1 + nue)) : between(2000, 8000);
        DefaultMaterial m = new DefaultMaterial("m" + i, "m" + i, epar, enor, nue, g, 1.6e-9, false);
        double yield = between(200, 500);
        m.setRParTen(i == 0 ? 2000 : i == 4 ? yield : between(800, 2500));
        m.setRParCom(i == 0 ? 1200 : i == 4 ? yield : between(500, 1800));
        m.setRNorTen(i == 0 ? 60 : i == 4 ? yield : between(20, 90));
        m.setRNorCom(i == 0 ? 200 : i == 4 ? yield : between(100, 300));
        m.setRShear(i == 0 ? 90 : i == 4 ? yield / Math.sqrt(3) : between(40, 130));
        m.setAlphaTPar(between(-1e-6, 5e-6));
        m.setAlphaTNor(between(1e-5, 4e-5));
        m.setBetaPar(between(0, 1e-3));
        m.setBetaNor(between(2e-3, 6e-3));
        boolean random = i > 0;
        put(m, P + ".MaxStrain.eps_x", random ? between(0.002, 0.012) : 0.003);
        put(m, P + ".MaxStrain.eps_y", random ? between(0.002, 0.012) : 0.003);
        put(m, P + ".MaxStrain.gamma_xy", random ? between(0.004, 0.02) : 0.006);
        put(m, P + ".MaxStrain.global_lokal", i % 2);
        put(m, P + ".TsaiWu.f12star", random ? between(-0.9, 0.5) : -0.5);
        put(m, P + ".ZTL.f12star", random ? between(-0.9, 0.5) : -0.5);
        put(m, "de.elamx.laminate.failure.Puck.pspd", i == 3 ? 0.0 : random ? between(0.1, 0.4) : 0.3);
        put(m, "de.elamx.laminate.failure.Puck.pspz", random ? between(0.1, 0.4) : 0.35);
        put(m, "de.elamx.laminate.failure.Puck.a0", random ? between(0.3, 0.8) : 0.5);
        put(m, "de.elamx.laminate.failure.Puck.lambda_min", i == 2 ? 1.0 : random ? between(0.3, 0.8) : 0.5);
        put(m, P + ".FMC.m", random ? between(2, 4) : 3.1);
        put(m, P + ".FMC.muesp", random ? between(0.05, 0.3) : 0.15);
        put(m, P + ".Rotem.em", random ? between(2000, 6000) : 4500);
        put(m, P + ".Rotem.rmc", random ? between(0.1, 100) : 50);
        put(m, P + ".Rotem.rmt", random ? between(0.1, 100) : 50);
        put(m, P + "Abaqus.AbaqusTsaiWu.f12star", random ? between(-0.9, 0.5) : -0.5);
        // A little above the transverse strength is where a closed surface exists
        put(m, P + "Abaqus.AbaqusTsaiWu.sigbiax", i == 1 ? m.getRNorTen() : i == 3 ? 5.0 * m.getRNorTen() : 0.0);
        put(m, P + "Autodesk.AutodeskTsaiWu.f12star", random ? between(-0.9, 0.5) : -0.5);
        put(m, P + "Autodesk.AutodeskTsaiWu.sigbiax", i == 2 ? m.getRNorTen() : 0.0);
        put(m, P + "Autodesk.AutodeskHashin.alp", random ? between(0, 1) : 1);
        put(m, P + "Autodesk.AutodeskHashin.R23", random ? between(30, 150) : 150);
        put(m, P + "LSDYNA.LSDYNAChangChang.beta", random ? between(0, 1) : 0);
        put(m, P + "LSDYNA.LSDYNATsaiWu.beta", random ? between(0, 1) : 0);
        put(m, P + "LSDYNA.LSDYNADaimlerCamanho.g1c", random ? between(0.1, 0.5) : 0.28);
        put(m, P + "LSDYNA.LSDYNADaimlerCamanho.g2c", random ? between(0.5, 1.5) : 0.79);
        put(m, P + "LSDYNA.LSDYNADaimlerPinho.alp0", random ? between(48, 58) : 53);
        put(m, P + "Ansys.AnsysLaRC03.g1c", random ? between(0.1, 0.5) : 0.28);
        put(m, P + "Ansys.AnsysLaRC03.g2c", random ? between(0.5, 1.5) : 0.79);
        put(m, P + "Ansys.AnsysLaRC03.alp0", random ? between(48, 58) : 53);
        OUT.print("material " + i);
        for (double v : new double[]{epar, enor, nue, g, m.getRParTen(), m.getRParCom(), m.getRNorTen(), m.getRNorCom(), m.getRShear(),
            m.getAlphaTPar(), m.getAlphaTNor(), m.getBetaPar(), m.getBetaNor()}) {
            OUT.print(" " + v);
        }
        for (String key : new TreeSet<>(m.getAdditionalValueKeySet())) {
            OUT.print(" " + key + "=" + m.getAdditionalValue(key));
        }
        OUT.println();
        return m;
    }

    static void put(DefaultMaterial m, String key, double value) {
        m.putAdditionalValue(key, value);
    }

    /** A stress of the size the material can take, single components often 0, with the strain that belongs to it. */
    static StressStrainState state(DefaultMaterial m) {
        double[] s = new double[3];
        int zero = random.nextInt(12);
        for (int k = 0; k < 3; k++) {
            boolean keep = zero > 6 || (zero < 3 ? zero == k : zero < 6 ? zero - 3 != k : true);
            double scale = k == 2 ? m.getRShear() : k == 0 ? m.getRParTen() : (m.getRNorTen() + m.getRNorCom()) / 2;
            s[k] = keep ? scale * between(-1, 1) * Math.pow(10, between(-1, 0.3)) : 0.0;
        }
        double nue21 = m.getNue12() * m.getEnor() / m.getEpar();
        return new StressStrainState(s, new double[]{s[0] / m.getEpar() - nue21 * s[1] / m.getEnor(),
            s[1] / m.getEnor() - m.getNue12() * s[0] / m.getEpar(), s[2] / m.getG()});
    }

    static StressStrainState times(StressStrainState s, double f) {
        double[] stress = s.getStress().clone();
        double[] strain = s.getStrain().clone();
        for (int k = 0; k < 3; k++) {
            stress[k] *= f;
            strain[k] *= f;
        }
        return new StressStrainState(stress, strain);
    }

    static void single(List<Criterion> criteria, DefaultMaterial material, int m, int count) {
        List<StressStrainState> states = new ArrayList<>();
        List<StressStrainState> constants = new ArrayList<>();
        List<DataLayer> layers = new ArrayList<>();
        for (int i = 0; i < count; i++) {
            StressStrainState s = state(material);
            StressStrainState c = times(state(material), 0.3);
            double angle = Math.rint(between(-90, 90));
            double thickness = random.nextInt(3) == 0 ? 0.0 : between(0.1, 3);
            states.add(s);
            constants.add(c);
            layers.add(new DataLayer("l", "l", material, angle, 0.125, criteria.get(0)) {
                @Override
                public boolean isEmbedded() {
                    return thickness > 0.0;
                }

                @Override
                public double getEmbeddedThickness() {
                    return thickness;
                }
            });
            OUT.print("state " + m + " " + angle + " " + thickness);
            for (double[] values : new double[][]{s.getStress(), s.getStrain(), c.getStress(), c.getStrain()}) {
                for (double v : values) {
                    OUT.print(" " + v);
                }
            }
            OUT.println();
        }
        for (Criterion criterion : criteria) {
            for (int i = 0; i < count; i++) {
                OUT.println("rf " + criterion.getClass().getName() + " " + m + " " + i
                        + " " + text(criterion, criterion.getCheckedReserveFactor(material, layers.get(i), states.get(i)))
                        + " " + text(criterion, criterion.getCheckedReserveFactor(material, layers.get(i), constants.get(i), states.get(i))));
            }
        }
    }

    /** Factor, type and the keys behind the failure's localized name. */
    static String text(Criterion criterion, ReserveFactor rf) {
        TreeSet<String> keys = new TreeSet<>();
        for (Class<?> c = criterion.getClass(); c != Object.class; c = c.getSuperclass()) {
            try {
                ResourceBundle bundle = ResourceBundle.getBundle(c.getPackageName() + ".Bundle", Locale.ENGLISH, c.getClassLoader());
                for (String key : bundle.keySet()) {
                    if (key.startsWith(c.getSimpleName() + ".") && bundle.getString(key).equals(rf.getFailureName())) {
                        keys.add(key.substring(key.indexOf('.') + 1));
                    }
                }
            } catch (MissingResourceException ex) {
                // the class has no texts of its own
            }
        }
        return rf.getMinimalReserveFactor() + " " + rf.getFailureType() + " " + (keys.isEmpty() ? "-" : String.join("|", keys));
    }

    static void laminates(List<Criterion> criteria, List<DefaultMaterial> materials) throws Exception {
        int[] used = {0, 1, 5, 14, 24, 13, 4, 9, 20, 22};
        double[][] stacks = {{0, 90, 90, 0}, {0, 45, -45, 90}, {30}, {0, 0, 90, -90, 90, 45, 45, 225, 0}, {20, -35, 60, 80, 0}, {0, 15}};
        for (int i = 0; i < 2 * stacks.length; i++) {
            double[] angles = stacks[i % stacks.length];
            Criterion criterion = criteria.get(used[i % used.length]);
            boolean symmetric = i % 3 == 1;
            boolean middle = i % 6 == 4;
            symmetric |= middle;
            boolean invert = i % 4 == 3;
            double offset = i % 5 == 2 ? 0.3 : 0.0;
            Laminat laminate = new Laminat("lam" + i, "lam" + i, false);
            OUT.print("laminate " + i + " " + symmetric + " " + middle + " " + invert + " " + offset);
            for (int k = 0; k < angles.length; k++) {
                int m = i < stacks.length ? i % 4 : k / 2 % 4;
                double thickness = k % 3 == 2 ? 0.25 : 0.125;
                laminate.addLayer(new DataLayer("l" + k, "l" + k, materials.get(m), angles[k], thickness, criterion));
                OUT.print(" " + angles[k] + "," + thickness + "," + m + "," + criterion.getClass().getName());
            }
            OUT.println();
            laminate.setSymmetric(symmetric);
            laminate.setWithMiddleLayer(middle);
            laminate.setInvertZ(invert);
            laminate.setOffset(offset);
            constant(laminate, i);
            for (int kind = 0; kind < 2; kind++) {
                body(laminate, i, kind);
            }
        }
    }

    static void constant(Laminat laminate, int i) {
        CLT_Laminate clt = new CLT_Laminate(laminate);
        for (int run = 0; run < 3; run++) {
            Loads loads = new Loads();
            loads.setN_x(between(-200, 200));
            loads.setN_y(between(-100, 100));
            loads.setN_xy(between(-50, 50));
            loads.setM_x(run == 1 ? between(-10, 10) : 0);
            loads.setDeltaT(between(-120, 60));
            loads.setDeltaH(run == 2 ? between(0, 1) : 0);
            boolean[] useStrain = new boolean[6];
            Strains strains = new Strains();
            if (run == 2) {
                useStrain[0] = true;
                strains.setEpsilon_x(between(-0.001, 0.002));
            }
            OUT.print("constant " + i + " " + loads.getN_x() + " " + loads.getN_y() + " " + loads.getN_xy() + " " + loads.getM_x()
                    + " " + loads.getDeltaT() + " " + loads.getDeltaH() + " " + useStrain[0] + " " + strains.getEpsilon_x());
            if (run < 2) {
                boolean all = run == 0;
                CLT_LastPlyFailureResult r = CLT_Calculator.determineValuesLastPlyFailure(clt, loads, new Strains(), new boolean[6], 0.1, 0.004, 0.9, all, true);
                OUT.print(" lpf " + r.getRf_first_epsilon() + " " + r.getExceedance_factor());
                for (int k = 0; k < r.getRf_min().length; k++) {
                    OUT.print(" " + r.getLayerNumber()[k] + "," + r.getRf_min()[k] + "," + r.getFailureType()[k]);
                }
            }
            CLT_Calculator.determineValues(clt, loads, strains, useStrain);
            OUT.print(" plies");
            for (CLT_LayerResult ply : CLT_Calculator.getLayerResults(clt, loads, strains, useStrain, true)) {
                OUT.print(" " + ply.getRr_lower().getMinimalReserveFactor() + "," + ply.getRr_lower().getFailureType()
                        + "," + ply.getRr_upper().getMinimalReserveFactor() + "," + ply.getRr_upper().getFailureType());
            }
            OUT.println();
        }
    }

    static void body(Laminat laminate, int i, int kind) throws Exception {
        ArrayList<Color> colors = new ArrayList<>();
        for (int k = 0; k < 64; k++) {
            colors.add(Color.RED);
        }
        PlyFailureCriterion body = new PlyFailureCriterion(laminate, colors, kind, 8);
        Method method = PlyFailureCriterion.class.getDeclaredMethod("getPointInformation");
        method.setAccessible(true);
        double[][][] points;
        try {
            points = (double[][][]) method.invoke(body);
        } catch (InvocationTargetException ex) {
            if (!(ex.getCause() instanceof ArithmeticException)) {
                throw ex;
            }
            OUT.println("body " + i + " " + kind + " refused");      // a ply without a reserve factor
            return;
        }
        for (int a = 0; a < points.length; a++) {
            OUT.print("body " + i + " " + kind + " " + a);
            for (double[] p : points[a]) {
                OUT.print(p[3] < 0 ? " open" : " " + p[0] + "," + p[1] + "," + p[2] + "," + (int) p[3]);
            }
            OUT.println();
        }
    }
}
