import de.elamx.clt.CLT_Laminate;
import de.elamx.clt.cutout.*;
import de.elamx.clt.plate.AdditionalCutoutGeometries.*;
import de.elamx.clt.springin.*;
import de.elamx.clt.springin.additionalmodels.EnhancedRadfordSpringInModel;
import de.elamx.export.Export;
import de.elamx.export.ExportOptions;
import de.elamx.export.Abaqus.AbaqusExport;
import de.elamx.export.Ansys.*;
import de.elamx.export.Nastran.*;
import de.elamx.export.lsdyna.*;
import de.elamx.laminate.*;
import de.elamx.micromechanics.Fiber;
import de.elamx.micromechanics.Matrix;
import de.elamx.micromechanics.addmicromechanicmodels.*;
import de.elamx.micromechanics.models.*;
import java.io.PrintStream;
import java.util.*;
import org.openide.filesystems.FileObject;
import org.openide.filesystems.FileUtil;

/** What the batch mode does not print: holes, spring-in, micromechanics, decks. */
public class DumpExtras {

    static final Random RND = new Random(20261229L);
    static final double[] ANGLES = {0.0, 45.0, -45.0, 90.0, 30.0, -60.0, 17.5};

    static double between(double low, double high) {
        return low + (high - low) * RND.nextDouble();
    }

    static DefaultMaterial material(int kind) {
        // Unidirectional, fabric, isotropic.
        double[][] v = {{141000, 9340, 0.35, 4500, 1.7e-9}, {54000, 53000, 0.045, 3500, 1.5e-9},
            {70000, 70000, 0.3, 70000 / 2.6, 2.7e-9}};
        double[] p = v[kind];
        DefaultMaterial m = new DefaultMaterial("m" + kind, "Mat" + kind, p[0], p[1], p[2], p[3], p[4], false);
        m.setAlphaTPar(kind == 2 ? 2.3e-5 : 1.2e-7);
        m.setAlphaTNor(kind == 2 ? 2.3e-5 : 3.1e-5);
        m.setBetaPar(0.0);
        m.setBetaNor(kind == 2 ? 0.0 : 0.3);
        m.setRParTen(1500.5);
        m.setRParCom(900.25);
        m.setRNorTen(41.5);
        m.setRNorCom(186.0);
        m.setRShear(83.0);
        if (kind == 0) {
            m.setG13(4400.0);
            m.setG23(3100.0);
        }
        return m;
    }

    static final DefaultMaterial[] MATERIALS = {material(0), material(1), material(2)};

    static Laminat laminate(List<DataLayer> layers, boolean symmetric, boolean middle, boolean invert, double offset) {
        Laminat l = new Laminat(UUID.randomUUID().toString(), "Lam", false);
        l.addLayers(layers);
        l.setSymmetric(symmetric);
        l.setWithMiddleLayer(middle);
        l.setInvertZ(invert);
        l.setOffset(offset);
        return l;
    }

    static DataLayer layer(int kind, double angle, double thickness) {
        return new DataLayer(UUID.randomUUID().toString(), "L", MATERIALS[kind], angle, thickness);
    }

    /** symmetric middle invert offset kind:angle:thickness ... */
    static String text(Laminat l) {
        StringBuilder s = new StringBuilder();
        s.append(l.isSymmetric()).append(' ').append(l.isWithMiddleLayer()).append(' ').append(l.isInvertZ())
                .append(' ').append(l.getOffset());
        for (Layer d : l.getOriginalLayers()) {
            s.append(' ').append(d.getMaterial().getName().substring(3)).append(':').append(d.getAngle())
                    .append(':').append(d.getThickness());
        }
        return s.toString();
    }

    static Laminat random(boolean symmetric) {
        List<DataLayer> layers = new ArrayList<>();
        int n = 1 + RND.nextInt(5);
        for (int i = 0; i < n; i++) {
            layers.add(layer(RND.nextInt(3), ANGLES[RND.nextInt(ANGLES.length)], RND.nextInt(3) * 0.05 + 0.1));
        }
        return laminate(layers, symmetric, symmetric && RND.nextBoolean(), false, 0.0);
    }

    static void cutouts(PrintStream out) {
        List<Laminat> laminates = new ArrayList<>();
        laminates.add(laminate(Arrays.asList(layer(2, 0, 2.0)), false, false, false, 0));
        laminates.add(laminate(Arrays.asList(layer(0, 0, 0.125), layer(0, 45, 0.125), layer(0, -45, 0.125),
                layer(0, 90, 0.125)), true, false, false, 0));
        laminates.add(laminate(Arrays.asList(layer(0, 0, 0.125), layer(0, 45, 0.125), layer(0, -45, 0.125),
                layer(0, 90, 0.125)), false, false, false, 0));
        laminates.add(laminate(Arrays.asList(layer(0, 0, 0.125), layer(0, 90, 0.25)), false, false, false, 0));
        for (int i = 0; i < 16; i++) {
            laminates.add(random(i % 2 == 0));
        }
        for (Laminat l : laminates) {
            for (int g = 0; g < 4; g++) {
                double a = 5.0 + RND.nextInt(10);
                double b = g == 0 || g == 2 ? a : 4.0 + RND.nextInt(10);
                int terms = 3 + RND.nextInt(5);
                CutoutGeometry geometry = g == 0 ? new CircularCutoutGeometry("c", a)
                        : g == 1 ? new EllipticalCutoutGeometry("e", a, b)
                        : g == 2 ? new SquareCutoutGeometry("s", a, terms)
                        : new RectangularCutoutGeometry("r", a, b, terms);
                double[] f = new double[6];
                for (int i = 0; i < 6; i++) {
                    f[i] = Math.round(between(-100, 100));
                }
                CLT_Laminate clt = new CLT_Laminate(l);
                CutoutResult r = Cutout.calc(clt, new CutoutInput(geometry, f[0], f[1], f[2], f[3], f[4], f[5], 25));
                out.println("case " + g + " " + a + " " + b + " " + terms + " " + clt.isSymmetric());
                out.println("laminate " + text(l));
                out.println("loads " + f[0] + " " + f[1] + " " + f[2] + " " + f[3] + " " + f[4] + " " + f[5]);
                for (int i = 0; i < r.getAlpha().length; i++) {
                    out.println(r.getAlpha()[i] + " " + r.getNxx()[i] + " " + r.getNyy()[i] + " " + r.getNxy()[i] + " "
                            + r.getMxx()[i] + " " + r.getMyy()[i] + " " + r.getMxy()[i] + " " + r.getNAlpha()[i] + " "
                            + r.getMAlpha()[i]);
                }
            }
        }
    }

    static void springIn(PrintStream out) {
        for (int i = 0; i < 40; i++) {
            Laminat l = random(true);
            double cr = between(-0.01, 0.0), cu = between(-0.01, 0.0);
            boolean enhanced = i % 2 == 1;
            SpringInModel model = enhanced ? new EnhancedRadfordSpringInModel("e", cr, cu) : new SimpleRadfordSpringInModel("s");
            SpringInInput in = new SpringInInput(model, between(20, 170), 10.0, between(1e-5, 6e-5), 20.0 + i, 180.0,
                    false, RND.nextBoolean());
            out.println(enhanced + " " + cr + " " + cu + " " + in.getAngle() + " " + in.getAlphat_thick() + " "
                    + in.getBaseTemp() + " " + in.getHardeningTemp() + " " + in.isZeroDegAsCircumDir() + " "
                    + model.getResult(new CLT_Laminate(l), in).getDeltaAngle() + " | " + text(l));
        }
    }

    static MicroMechModel model(Class<? extends MicroMechModel> c) throws Exception {
        FileObject o = FileUtil.createMemoryFileSystem().getRoot().createData(c.getSimpleName(), "instance");
        for (String color : new String[]{"color.r", "color.g", "color.b"}) {
            o.setAttribute(color, "0.5");
        }
        return c.getConstructor(FileObject.class).newInstance(o);
    }

    static void micro(PrintStream out) throws Exception {
        String[] codes = {"rule_of_mixture", "abolinsh", "chamis", "halpin_tsai", "hopkins_chamis", "puck", "hsb_37102_02"};
        List<Class<? extends MicroMechModel>> classes = Arrays.asList(Mischungsregel_m.class, Abolinsh.class, Chamis.class,
                HalpinTsai.class, HopkinsChamis.class, Puck.class, HSB3710202.class);
        // e_par e_nor nue12 g rho | e nue rho: carbon, glass, equal, soft fibre.
        double[][] pairs = {{230000, 15000, 0.2, 50000, 1.8e-9, 3500, 0.35, 1.2e-9},
            {73000, 73000, 0.22, 30000, 2.55e-9, 3400, 0.36, 1.18e-9},
            {4000, 4000, 0.3, 4000 / 2.6, 1.2e-9, 4000, 0.3, 1.2e-9},
            {3000, 3000, 0.3, 1100, 1.1e-9, 4500, 0.35, 1.2e-9}};
        for (int c = 0; c < codes.length; c++) {
            MicroMechModel m = model(classes.get(c));
            for (double[] p : pairs) {
                Fiber f = new Fiber("f", "f", p[0], p[1], p[2], p[3], p[4], false);
                Matrix x = new Matrix("m", "m", p[5], p[6], p[7], false);
                for (double phi : new double[]{0.0, 0.1, 0.35, 0.6, 0.7}) {
                    StringBuilder s = new StringBuilder(codes[c]);
                    for (double v : p) {
                        s.append(' ').append(v);
                    }
                    out.println(s + " " + phi + " " + m.getE11(f, x, phi) + " " + m.getE22(f, x, phi) + " "
                            + m.getNue12(f, x, phi) + " " + m.getG12(f, x, phi));
                }
            }
        }
    }

    static void deck(PrintStream out, String name, Laminat l, Export<? extends ExportOptions> e, boolean all) {
        e.getOptions().setHygrothermal(all);
        e.getOptions().setStrength(all);
        out.println("=== " + name + " " + all + " | " + text(l));
        out.println(e.export().replace("\r\n", "\n"));
    }

    static void exports(PrintStream out) {
        List<Laminat> laminates = Arrays.asList(
                laminate(Arrays.asList(layer(0, 0, 0.125), layer(1, 45, 0.25), layer(0, -45, 0.125)), true, true, false, 0),
                laminate(Arrays.asList(layer(0, 0, 0.125), layer(2, 45, 0.3), layer(1, 17.5, 0.2), layer(0, -60, 0.125)),
                        false, false, false, 0.4),
                laminate(Arrays.asList(layer(0, 30, 0.125), layer(0, 90, 0.2)), true, false, true, -0.25));
        for (Laminat l : laminates) {
            for (boolean all : new boolean[]{false, true}) {
                deck(out, "abaqus", l, new AbaqusExport(l), all);
                for (int t = 0; t < 2; t++) {
                    AnsysExport e = new AnsysExport(l);
                    e.getOptions().setExportType(t);
                    deck(out, t == 0 ? "ansys_section" : "ansys_real", l, e, all);
                }
                for (int t = 0; t < 3; t++) {
                    NastranExport e = new NastranExport(l);
                    e.getOptions().setFormatType(t);
                    deck(out, new String[]{"nastran_small", "nastran_large", "nastran_free"}[t], l, e, all);
                }
                deck(out, "lsdyna_22", l, new LS_Dyna_Mat22_Writer(l, 1, 1, 1), all);
                deck(out, "lsdyna_54", l, new LS_Dyna_Mat54_55_Writer(l, 1000, 0.001, 1, "54.0"), all);
                deck(out, "lsdyna_55", l, new LS_Dyna_Mat54_55_Writer(l, 1, 1, 1, "55.0"), all);
                deck(out, "lsdyna_58", l, new LS_Dyna_Mat58_Writer(l, 1000, 0.001, 1), all);
            }
        }
    }

    interface Dump {
        void to(PrintStream out) throws Exception;
    }

    static void file(String name, Dump dump) throws Exception {
        try (PrintStream out = new PrintStream(name, "UTF-8")) {
            dump.to(out);
        }
    }

    public static void main(String[] args) throws Exception {
        System.setProperty("line.separator", "\n");
        Locale.setDefault(Locale.ENGLISH);
        file(args[0] + "/cutout_java.txt", DumpExtras::cutouts);
        file(args[0] + "/micro_springin_java.txt", DumpExtras::springIn);
        file(args[0] + "/micro_java.txt", DumpExtras::micro);
        file(args[0] + "/export_java.txt", DumpExtras::exports);
    }
}
