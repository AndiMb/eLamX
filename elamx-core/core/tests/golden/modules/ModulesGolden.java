// Lets eLamX (Java) calculate many random drapings and sandwiches and writes
// inputs and results to draping.json and sandwich.json. See ../README.md for how
// to run it.

import de.elamx.clt.CLT_Laminate;
import de.elamx.draping.Body;
import de.elamx.draping.DrapedNet;
import de.elamx.draping.DrapingCalculator;
import de.elamx.draping.DrapingInput;
import de.elamx.draping.Fabric;
import de.elamx.draping.StartLine;
import de.elamx.draping.Surface;
import de.elamx.laminate.DataLayer;
import de.elamx.laminate.DefaultMaterial;
import de.elamx.laminate.Laminat;
import de.elamx.laminate.eLamXLookup;
import de.elamx.laminate.failure.Criterion;
import de.elamx.sandwich.CoreTemplate;
import de.elamx.sandwich.EdgeSupport;
import de.elamx.sandwich.MeshQuality;
import de.elamx.sandwich.Quantity;
import de.elamx.sandwich.Reserve;
import de.elamx.sandwich.SandwichCalculator;
import de.elamx.sandwich.SandwichInput;
import de.elamx.sandwich.SandwichResult;
import de.elamx.sandwich.Structure;
import de.elamx.sandwichui.SandwichLoadSaveHook;
import de.elamx.sandwichui.SandwichModuleData;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Random;
import javax.xml.parsers.DocumentBuilderFactory;
import javax.xml.transform.OutputKeys;
import javax.xml.transform.Transformer;
import javax.xml.transform.TransformerFactory;
import javax.xml.transform.dom.DOMSource;
import javax.xml.transform.stream.StreamResult;
import org.openide.filesystems.FileObject;
import org.openide.filesystems.FileUtil;
import org.openide.loaders.DataObject;
import org.w3c.dom.Document;
import org.w3c.dom.Element;

public class ModulesGolden {

    private static final Random RANDOM = new Random(20261230);

    public static void main(String[] args) throws Exception {
        Locale.setDefault(Locale.ENGLISH);
        Path target = Path.of(args[0]);
        draping(target.resolve("draping.json"));
        sandwich(target.resolve("sandwich.json"));
        sandwichFile(target.resolve("sandwich.elamx"));
    }

    // ---- JSON -------------------------------------------------------------

    private static String json(Object value) {
        if (value instanceof Map<?, ?> map) {
            List<String> entries = new ArrayList<>();
            map.forEach((k, v) -> entries.add("\"" + k + "\":" + json(v)));
            return "{" + String.join(",", entries) + "}";
        }
        if (value instanceof List<?> list) {
            return "[" + String.join(",", list.stream().map(ModulesGolden::json).toList()) + "]";
        }
        if (value instanceof double[] array) {
            return json(java.util.Arrays.stream(array).boxed().toList());
        }
        if (value instanceof Double number && !Double.isFinite(number)) {
            return "null";
        }
        return value instanceof String text ? "\"" + text.replace("\\", "\\\\").replace("\"", "\\\"") + "\"" : String.valueOf(value);
    }

    private static Map<String, Object> map(Object... pairs) {
        Map<String, Object> map = new LinkedHashMap<>();
        for (int i = 0; i < pairs.length; i += 2) {
            map.put((String) pairs[i], pairs[i + 1]);
        }
        return map;
    }

    /** One case to a line, so that a changed case is one changed line. */
    private static void write(Path file, List<Object> cases) throws IOException {
        Files.writeString(file, "[\n" + String.join(",\n", cases.stream().map(ModulesGolden::json).toList()) + "\n]\n");
        System.out.println(file + ": " + cases.size());
    }

    private static double between(double from, double to) {
        // Few digits keep the file readable
        double value = from + RANDOM.nextDouble() * (to - from);
        double unit = Math.pow(10.0, Math.floor(Math.log10(Math.max(1.0e-30, Math.abs(value)))) - 3.0);
        return Math.clamp(Double.parseDouble(String.format(Locale.ROOT, "%.4g", Math.rint(value / unit) * unit)), from, to);
    }

    @SafeVarargs
    private static <T> T pick(T... values) {
        return values[RANDOM.nextInt(values.length)];
    }

    // ---- Draping ----------------------------------------------------------

    private static void draping(Path file) throws IOException {
        List<Object> cases = new ArrayList<>();
        for (Body body : Body.values()) {
            for (int k = 0; k < 20; k++) {
                double[] v = body.getInitialValues();
                for (int i = 0; i < v.length && k > 1; i++) {
                    Body.Parameter p = body.getParameters().get(i);
                    int choice = RANDOM.nextInt(5);
                    v[i] = choice == 0 ? p.minimum() : choice == 1 ? p.maximum() : between(p.minimum(), p.maximum());
                }
                Surface s = body.create(v);
                double u = k < 2 ? 0.0 : pick(-1.0, 0.0, between(-1.0, 1.0), between(-1.0, 1.0));
                double w = k < 2 ? 0.0 : pick(1.0, 0.0, between(-1.0, 1.0), between(-1.0, 1.0));
                double spacing = k < 2 ? s.getSize() / 60.0
                        : between(DrapingInput.getMinimumSpacing(s) + 0.3 * (DrapingInput.getMaximumSpacing(s) - DrapingInput.getMinimumSpacing(s)), DrapingInput.getMaximumSpacing(s));
                DrapingInput input = new DrapingInput(s, u, w, k < 2 ? 30.0 * k : between(-180.0, 180.0), k % 3 == 0 ? 90.0 : between(30.0, 150.0),
                        spacing, k % 4 == 1 ? Fabric.UNIDIRECTIONAL : Fabric.WOVEN, k % 5 == 2 ? StartLine.SECTION : StartLine.GEODESIC);
                cases.add(draped(body, v, input));
            }
        }
        // Coarse cells around a narrow body: the ply lies 12 % double, which the port has to show as well
        double[] narrow = {30.0, 30.0, 264.5869538001716};
        cases.add(draped(Body.ELLIPSOID, narrow, new DrapingInput(Body.ELLIPSOID.create(narrow), -0.6098952982574701, 1.0, -136.3301203586161,
                99.71895659342408, 14.201458906754851, Fabric.UNIDIRECTIONAL, StartLine.SECTION)));
        write(file, cases);
    }

    private static Object draped(Body body, double[] v, DrapingInput input) {
        DrapedNet net = DrapingCalculator.drape(input);
        List<Object> cells = new ArrayList<>();
        int n = net.getCellCount();
        for (int c = 0; c < n; c += Math.max(1, n / 7)) {
            double[] p = net.getPoint(c, 0.5, 0.5), q = net.getPatternPoint(c, 0.5, 0.5);
            cells.add(new double[]{net.getWarpIndex(c), net.getWeftIndex(c), net.getShear(c), net.getWarpDeviation(c), net.getWeftDeviation(c),
                net.getArea(c), net.getThicknessFactor(c), p[0], p[1], p[2], q[0], q[1]});
        }
        return map("input", map("body", body.name().toLowerCase(), "dimensions", v, "start_u", input.startU(), "start_v", input.startV(), "warp_angle", input.warpAngle(),
                "weave_angle", input.weaveAngle(), "spacing", input.spacing(), "fabric", input.fabric().name().toLowerCase(),
                "start_line", input.startLine().name().toLowerCase()),
                "cells", n, "maximum_shear", net.getMaximumShear(), "mean_shear", net.getMeanShear(),
                "maximum_deviation", net.getMaximumDeviation(), "mean_deviation", net.getMeanDeviation(),
                "maximum_thickness_factor", net.getMaximumThicknessFactor(), "coverage", net.getCoverage(), "covered_area", net.getCoveredArea(),
                "pattern_area", net.getPatternArea(), "body_area", input.surface().getArea(),
                "share_above_10", net.getShareAbove(10.0), "share_above_45", net.getShareAbove(45.0), "samples", cells);
    }

    // ---- Sandwich ---------------------------------------------------------

    private static final Map<String, String> CRITERIA = new LinkedHashMap<>();

    static {
        String add = "de.elamx.laminate.addFailureCriteria.";
        CRITERIA.put("puck", "de.elamx.laminate.failure.Puck");
        CRITERIA.put("max_stress", add + "MaxStress");
        CRITERIA.put("tsai_wu", add + "TsaiWu");
        CRITERIA.put("tsai_hill", add + "TsaiHill");
        CRITERIA.put("hashin", add + "Hashin");
        CRITERIA.put("fibre_failure", add + "FibreFailure");
        CRITERIA.put("von_mises", "de.elamx.laminate.addFailureCriteriaMetal.vonMises");
    }

    private static Criterion criterion(String id) throws Exception {
        FileObject file = FileUtil.createMemoryFileSystem().getRoot().createData("criterion");
        file.setAttribute("displayName", id);
        file.setAttribute("description", "");
        for (String color : new String[]{"color.r", "color.g", "color.b"}) {
            file.setAttribute(color, "0.5");
        }
        return (Criterion) Class.forName(CRITERIA.get(id)).getConstructor(FileObject.class).newInstance(file);
    }


    private static DefaultMaterial material(String id, Map<String, Object> materials, double[] v, boolean strengths) throws Exception {
        DefaultMaterial m = new DefaultMaterial(id, id, v[0], v[1], v[2], v[3], v[4], false);
        m.setG13(v[5]);
        m.setG23(v[6]);
        double f = strengths ? 1.0 : 0.0;
        m.setRParTen(v[7]);
        m.setRParCom(v[8]);
        m.setRNorTen(v[9]);
        m.setRNorCom(v[10]);
        m.setRShear(f * v[11]);
        Map<String, Object> additional = new LinkedHashMap<>();
        for (String[] key : new String[][]{{"de.elamx.laminate.failure.Puck", "PSPD", "0.3"}, {"de.elamx.laminate.failure.Puck", "PSPZ", "0.35"},
            {"de.elamx.laminate.failure.Puck", "A0", "0.5"}, {"de.elamx.laminate.failure.Puck", "LAMBDA_MIN", "0.5"},
            {"de.elamx.laminate.addFailureCriteria.TsaiWu", "F12_STAR", "-0.5"}}) {
            String name = (String) Class.forName(key[0]).getField(key[1]).get(null);
            m.putAdditionalValue(name, Double.parseDouble(key[2]));
            additional.put(name, Double.parseDouble(key[2]));
        }
        materials.put(id, map("id", id, "name", id, "e_par", v[0], "e_nor", v[1], "nue12", v[2], "g", v[3], "g13", v[5], "g23", v[6], "rho", v[4],
                "alpha_t_par", 0.0, "alpha_t_nor", 0.0, "beta_par", 0.0, "beta_nor", 0.0, "r_par_ten", v[7], "r_par_com", v[8], "r_nor_ten", v[9],
                "r_nor_com", v[10], "r_shear", f * v[11], "additional_values", additional));
        return m;
    }

    private static Laminat laminate(String name, List<DefaultMaterial> materials, Map<String, Object> json) throws Exception {
        boolean symmetric = RANDOM.nextInt(4) == 0;
        Laminat laminate = new Laminat(name, name, false);
        List<Object> layers = new ArrayList<>();
        int count = 1 + RANDOM.nextInt(4);
        for (int i = 0; i < count; i++) {
            DefaultMaterial m = materials.get(RANDOM.nextInt(materials.size()));
            double angle = pick(0.0, 90.0, 45.0, -45.0, between(-90.0, 90.0)), t = pick(0.125, 0.25, 0.5, 1.0);
            String id = m.getEpar() == m.getEnor() ? pick("von_mises", "max_stress") : pick(CRITERIA.keySet().stream().filter(c -> !c.equals("von_mises")).toArray(String[]::new));
            DataLayer layer = new DataLayer(name + i, name + i, m, angle, t);
            layer.setCriterion(criterion(id));
            laminate.addLayer(layer);
            layers.add(map("id", name + i, "name", name + i, "angle", layer.getAngle(), "thickness", t, "material_id", m.getUUID(), "criterion_id", id));
        }
        laminate.setSymmetric(symmetric);
        json.putAll(map("id", name, "name", name, "layers", layers, "symmetric", symmetric, "with_middle_layer", false, "invert_z", false, "offset", 0.0));
        return laminate;
    }

    private static void sandwich(Path file) throws Exception {
        List<Object> cases = new ArrayList<>();
        for (int k = 0; k < 60; k++) {
            Map<String, Object> materials = new LinkedHashMap<>();
            // One in ten has a material without a shear strength
            List<DefaultMaterial> list = List.of(
                    material("cfk", materials, new double[]{140000.0, 9000.0, 0.3, 4600.0, 1.6e-9, 0.0, 0.0, 1500.0, 1100.0, 50.0, 200.0, 70.0}, true),
                    material("gfk", materials, new double[]{45000.0, 12000.0, 0.28, 4500.0, 2.0e-9, 4500.0, 4000.0, 1000.0, 700.0, 40.0, 140.0, 60.0}, k % 10 != 9),
                    material("alu", materials, new double[]{70000.0, 70000.0, 0.3, 26923.0769, 2.7e-9, 0.0, 0.0, 200.0, 200.0, 200.0, 200.0, 115.0}, true));
            SandwichInput input = new SandwichInput();
            CoreTemplate core = CoreTemplate.values()[k % 3];
            core.getValues().forEach(input::set);
            input.setMesh(k % 12 == 5 ? MeshQuality.MEDIUM : MeshQuality.COARSE);
            input.set(Quantity.CORE_THICKNESS, between(5.0, 40.0));
            input.set(Quantity.CORE_ANGLE, pick(0.0, 90.0, between(-90.0, 90.0)));
            if (k % 4 == 3) {
                input.setStructure(Structure.BENDING);
                input.set(Quantity.LENGTH, 500.0);
                input.set(Quantity.WIDTH, between(30.0, 120.0));
                input.set(Quantity.SUPPORT_SPAN, between(200.0, 480.0));
                input.set(Quantity.LOAD_SPAN, k % 8 == 3 ? 0.0 : between(20.0, 180.0));
                input.set(Quantity.PAD_WIDTH, between(5.0, 20.0));
                input.set(Quantity.FORCE, between(-500.0, 2000.0));
            } else {
                input.set(Quantity.LENGTH, between(150.0, 900.0));
                input.set(Quantity.WIDTH, between(150.0, 900.0));
                input.set(Quantity.PRESSURE, pick(0.0, between(-0.05, 0.05)));
                if (k % 4 != 0) {
                    input.set(Quantity.NX, between(-150.0, 50.0));
                    input.set(Quantity.NY, pick(0.0, between(-80.0, 40.0)));
                    input.set(Quantity.NXY, pick(0.0, between(-60.0, 60.0)));
                }
                for (int e = 0; e < 4; e++) {
                    input.setEdge(e, k < 8 ? EdgeSupport.SIMPLE : pick(EdgeSupport.values()));
                }
                if (SandwichCalculator.getInputError(input) != null) {
                    input.setEdge(0, EdgeSupport.CLAMPED);
                }
            }
            Map<String, Object> upper = new LinkedHashMap<>(), lower = new LinkedHashMap<>();
            CLT_Laminate top = new CLT_Laminate(laminate("top", list, upper));
            CLT_Laminate bottom = RANDOM.nextInt(3) == 0 ? new CLT_Laminate(laminate("bottom", list, lower)) : null;
            Map<String, Object> values = map("structure", input.getStructure().name().toLowerCase(), "mesh", input.getMesh().name().toLowerCase());
            List<Object> edges = new ArrayList<>();
            for (int e = 0; e < 4; e++) {
                edges.add(input.getEdge(e).name().toLowerCase());
            }
            values.put("edges", edges);
            for (Quantity q : Quantity.values()) {
                values.put(q.name().toLowerCase(), input.get(q));
            }
            Map<String, Object> request = map("input", values, "upper", upper, "lower", bottom == null ? null : lower, "materials", materials);
            SandwichResult result;
            try {
                result = SandwichCalculator.calculate(input, top, bottom);
            } catch (ArithmeticException ex) {
                cases.add(map("request", request, "error", ex.getMessage()));
                continue;
            }
            Map<String, Object> reserves = new LinkedHashMap<>();
            for (Map.Entry<de.elamx.sandwich.Check, Reserve> e : result.getReserves().entrySet()) {
                reserves.put(e.getKey().name().toLowerCase(), e.getValue().value());
            }
            int nx = result.getX().length, ny = result.getY().length;
            List<Object> samples = new ArrayList<>();
            for (int i = 1; i < nx - 1; i += Math.max(1, nx / 4)) {
                for (int j = 1; j < ny - 1; j += Math.max(1, ny / 3)) {
                    samples.add(new double[]{i, j, result.getDisplacement(0, i, j, 0), result.getDisplacement(1, i, j, 1), result.getDisplacement(2, i, j, 2),
                        result.getFieldReserve(0, i, j), result.getFieldReserve(1, i, j), result.getFieldReserve(2, i, j)});
                }
            }
            cases.add(map("request", request, "reserves", reserves, "critical",
                    result.getCriticalCheck() == null ? null : result.getCriticalCheck().name().toLowerCase(), "warnings", result.getWarnings().size(),
                    "deflection", result.getDeflection(), "area_weight", result.getAreaWeight(), "unknowns", result.getUnknowns(),
                    "eigenvalues", result.getEigenvalues(), "grid", new double[]{nx, ny}, "samples", samples));
        }
        write(file, cases);
    }

    // ---- Project file -----------------------------------------------------

    /** What eLamX itself writes for two sandwiches. */
    private static void sandwichFile(Path file) throws Exception {
        // Without a file the lookup takes nothing
        eLamXLookup.getDefault().setDataObject(DataObject.find(FileUtil.createMemoryFileSystem().getRoot()));
        SandwichInput input = new SandwichInput();
        input.setStructure(Structure.BENDING);
        input.setMesh(MeshQuality.FINE);
        EdgeSupport[] edges = {EdgeSupport.FREE, EdgeSupport.SIMPLE, EdgeSupport.CLAMPED, EdgeSupport.FREE};
        for (int e = 0; e < edges.length; e++) {
            input.setEdge(e, edges[e]);
        }
        for (Quantity quantity : Quantity.values()) {
            input.set(quantity, 1.5 + quantity.ordinal());
        }
        input.set(Quantity.NX, -1.25e-10);
        SandwichModuleData first = new SandwichModuleData(input, new Laminat("lam-1", "upper", false));
        first.setLowerLaminate(new Laminat("lam-2", "lower", false));
        first.setMirrored(false);
        first.setName("Prüfkörper <1> & \"2\"");
        SandwichModuleData second = new SandwichModuleData(new SandwichInput(), null);
        second.setName("leer");
        eLamXLookup.getDefault().add(first);
        eLamXLookup.getDefault().add(second);

        Document doc = DocumentBuilderFactory.newInstance().newDocumentBuilder().newDocument();
        Element root = doc.createElement("elamx");
        root.setAttribute("version", "1");
        doc.appendChild(root);
        new SandwichLoadSaveHook().store(doc, root);
        Transformer transformer = TransformerFactory.newInstance().newTransformer();
        transformer.setOutputProperty(OutputKeys.INDENT, "yes");
        transformer.transform(new DOMSource(doc), new StreamResult(file.toFile()));
        System.out.println(file);
    }
}
