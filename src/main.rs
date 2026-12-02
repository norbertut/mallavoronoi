use mallavoronoi::{adaptive, io, mesh, pipeline, presets, server, stats, tubes, voronoi};
use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

const USAGE: &str = "\
MallaVoronoi: efecto Voronoi para mallas 3D.

Sin argumentos (o doble clic): abre la aplicacion web en el navegador.

Uso:
  mallavoronoi serve [--port P] [--no-browser]
                                       Aplicacion web local (por defecto puerto 5000)
  mallavoronoi tubes <entrada> <salida.stl|ply> [opciones]
                                       Proceso completo por linea de comandos
      --tube D         diametro del tubo en mm; el numero de celdas sale del
                       area de la pieza (manda sobre --seeds y --radius-frac)
      --max-cells N    tope de celdas con --tube (por defecto 15000)
      --seeds N        celdas Voronoi (por defecto 641 = estandar)
      --radius-frac F  radio del tubo / lado de celda (por defecto 0.107)
      --lloyd L        relajacion de las semillas (por defecto 5)
      --adaptive       celdas segun el detalle (pequenas en zonas finas y
                       curvas, grandes en las lisas; mismo grosor de tubo)
      --adapt-max M    celda mas grande respecto a la estandar (por defecto 2;
                       mas contraste = 3)
      --adapt-min K    celda minima en diametros de tubo (por defecto 3)
      --rng S          semilla aleatoria (mismo valor = mismo resultado)
      --faces N        reducir hasta N caras (por defecto 2000000)
      --reduce P       o quitar un % fijo de caras (0 = sin reducir)
      --organic N      suavizado organico (por defecto 40; 0 = geometria exacta)
      --voxel-frac V --blend-frac K --blend-mode hard|smooth|angle
      --smooth N --rounds R
      --stats          metricas al final (grosor, agujeros, anillos de cilindro)
  mallavoronoi stats <malla> [--rings] Metricas de una malla ya hecha
  mallavoronoi curves <entrada> <curvas.obj> [--seeds N] [--rng S] [--lloyd L]
                                       Solo las curvas Voronoi (OBJ de lineas)
  mallavoronoi info <malla>            Datos basicos de una malla
  mallavoronoi convert <entrada> <salida> [--seeds N]
                                       Convierte (y subdivide si --seeds)
  mallavoronoi --version";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        None => serve_cmd(&[]),
        Some("serve") => serve_cmd(&args[1..]),
        Some("info") if args.len() == 2 => info(Path::new(&args[1])),
        Some("stats") if args.len() >= 2 => stats_cmd(&args[1..]),
        Some("convert") if args.len() >= 3 => convert(&args[1..]),
        Some("curves") if args.len() >= 3 => curves(&args[1..]),
        Some("tubes") if args.len() >= 3 => tubes_cmd(&args[1..]),
        Some("--version") => {
            println!("MallaVoronoi {}", mallavoronoi::VERSION);
            Ok(())
        }
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn serve_cmd(args: &[String]) -> std::io::Result<()> {
    let port: u16 = opt(args, "--port", 5000)?;
    let (url, srv) = server::bind(port).map_err(std::io::Error::other)?;
    println!("============================================================");
    println!("  MallaVoronoi {}", mallavoronoi::VERSION);
    println!();
    let open = !args.iter().any(|a| a == "--no-browser");
    if open {
        println!("  La aplicación se ha abierto en tu navegador: {url}");
        println!("  (si no se abre, copia esa dirección en el navegador)");
    } else {
        println!("  Abre esta dirección en tu navegador: {url}");
    }
    println!("  No cierres esta ventana mientras la uses.");
    println!("  Para salir: cierra la pestaña del navegador y esta ventana.");
    println!();
    if open {
        println!("  The app has opened in your browser: {url}");
    } else {
        println!("  Open this address in your browser: {url}");
    }
    println!("  Keep this window open while you use it.");
    println!("  To quit: close the browser tab and this window.");
    println!("============================================================");
    if open {
        server::open_browser(&url);
    }
    server::serve(srv);
    Ok(())
}

fn print_stats(m: &mesh::Mesh) {
    let (lo, hi) = m.bounds();
    println!("  vertices:    {}", m.vertices.len());
    println!("  caras:       {}", m.faces.len());
    println!("  area:        {:.3}", m.area());
    println!("  volumen:     {:.3}", m.volume());
    println!("  arista media:{:.4}", m.mean_edge_length());
    println!(
        "  watertight:  {}",
        if m.is_watertight() { "si" } else { "no" }
    );
    println!(
        "  caja:        {:.2} x {:.2} x {:.2}",
        hi[0] - lo[0],
        hi[1] - lo[1],
        hi[2] - lo[2]
    );
}

fn stats_cmd(args: &[String]) -> std::io::Result<()> {
    let path = Path::new(&args[0]);
    let m = io::load(path)?;
    println!("{}", path.display());
    println!(
        "{}",
        stats::compute(&m, args.iter().any(|a| a == "--rings"))
    );
    Ok(())
}

fn info(path: &Path) -> std::io::Result<()> {
    let t = Instant::now();
    let m = io::load(path)?;
    println!(
        "{} (cargado en {:.2}s)",
        path.display(),
        t.elapsed().as_secs_f64()
    );
    print_stats(&m);
    Ok(())
}

/// Valor numerico de una opcion `--nombre N`, o `default` si no aparece.
fn opt<T: std::str::FromStr>(args: &[String], name: &str, default: T) -> std::io::Result<T> {
    match args.iter().position(|a| a == name) {
        None => Ok(default),
        Some(i) => args
            .get(i + 1)
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| std::io::Error::other(format!("{name} necesita un valor valido"))),
    }
}

/// Como `opt` pero sin valor por defecto (None si no aparece).
fn opt_some<T: std::str::FromStr>(args: &[String], name: &str) -> std::io::Result<Option<T>> {
    match args.iter().position(|a| a == name) {
        None => Ok(None),
        Some(i) => args
            .get(i + 1)
            .and_then(|s| s.parse().ok())
            .map(Some)
            .ok_or_else(|| std::io::Error::other(format!("{name} necesita un valor valido"))),
    }
}

fn curves(args: &[String]) -> std::io::Result<()> {
    let (input, output) = (Path::new(&args[0]), Path::new(&args[1]));
    let seeds: usize = opt(args, "--seeds", presets::DEFAULT_CELLS)?;
    let rng: u64 = opt(args, "--rng", 1)?;
    let t = Instant::now();
    let m = io::load(input)?;
    let t_load = t.elapsed().as_secs_f64();
    let m = mesh::ensure_resolution(m, seeds, pipeline::MAX_SUBDIVIDED_FACES);
    let t_sub = t.elapsed().as_secs_f64();
    let c = voronoi::generate_curves(
        &m,
        seeds,
        rng,
        opt(args, "--lloyd", presets::DEFAULT_LLOYD)?,
    );
    let t_vor = t.elapsed().as_secs_f64();
    std::fs::write(output, voronoi::curves_to_obj(&c.paths))?;
    let pts: usize = c.paths.iter().map(Vec::len).sum();
    println!(
        "{} semillas, {} curvas ({} puntos), cell_side={:.3}, tube_r(normal)={:.4}",
        c.seeds.len(),
        c.paths.len(),
        pts,
        c.cell_side,
        c.cell_side * presets::DEFAULT_RADIUS_FRAC
    );
    println!(
        "tiempos: carga {:.2}s, subdivision {:.2}s, voronoi {:.2}s",
        t_load,
        t_sub - t_load,
        t_vor - t_sub
    );
    Ok(())
}

fn tubes_cmd(args: &[String]) -> std::io::Result<()> {
    let (input, output) = (Path::new(&args[0]), Path::new(&args[1]));
    let d = pipeline::Options::default();
    let rd = d.refine;
    let opts = pipeline::Options {
        cells: opt(args, "--seeds", d.cells)?,
        rng: opt(args, "--rng", d.rng)?,
        lloyd: opt(args, "--lloyd", d.lloyd)?,
        radius_frac: opt(args, "--radius-frac", d.radius_frac)?,
        voxel_frac: opt_some(args, "--voxel-frac")?,
        blend_frac: opt_some(args, "--blend-frac")?,
        blend_mode: match args.iter().position(|a| a == "--blend-mode") {
            Some(i) => Some(
                args.get(i + 1)
                    .ok_or_else(|| std::io::Error::other("--blend-mode necesita un valor"))?
                    .parse()
                    .map_err(std::io::Error::other)?,
            ),
            None => None,
        },
        refine: tubes::RefineOpts {
            rounds: opt(args, "--rounds", rd.rounds)?,
            smooth_iters: opt(args, "--smooth", rd.smooth_iters)?,
            // --reduce P (porcentaje; 0 = sin reducir) tiene prioridad sobre
            // --faces N (objetivo de caras, por defecto 2M).
            reduction: if args.iter().any(|a| a == "--reduce") {
                match opt(args, "--reduce", 0.0)? {
                    p if p <= 0.0 => tubes::Reduction::None,
                    p => tubes::Reduction::Percent(p),
                }
            } else {
                tubes::Reduction::Faces(opt(args, "--faces", tubes::DEFAULT_TARGET_FACES)?)
            },
            organic_iters: opt(args, "--organic", rd.organic_iters)?,
        },
        // --adaptive: celdas segun el detalle; --adapt-max M cambia el tamano
        // de la celda mas grande respecto a la estandar (por defecto 2).
        adaptive: if args.iter().any(|a| a == "--adaptive" || a == "--adapt-max") {
            Some(opt(args, "--adapt-max", adaptive::DEFAULT_MAX)?)
        } else {
            None
        },
        adapt_min: opt(args, "--adapt-min", d.adapt_min)?,
        // --tube D: diametro del tubo en mm; el numero de celdas sale del
        // area (--seeds y --radius-frac dejan de mandar).
        tube_mm: opt_some(args, "--tube")?,
        hole_scale: d.hole_scale,
        max_cells: opt(args, "--max-cells", d.max_cells)?,
    };
    let out = pipeline::run(io::load(input)?, &opts).map_err(std::io::Error::other)?;
    let ext = output.extension().and_then(|e| e.to_str()).unwrap_or("");
    let name = output
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("MallaVoronoi");
    std::fs::write(output, pipeline::encode(&out, ext, name)?)?;
    if out.parts.len() > 1 {
        println!(
            "{} piezas procesadas por separado ({} demasiado pequenas, sin tocar)",
            out.parts.len() - out.untouched(),
            out.untouched()
        );
    }
    let p = out.params;
    println!(
        "{} curvas, r={:.4}, voxel={:.4}, blend={:.4} ({:?}), {}x(proyeccion + {} Taubin), \
         organico {}, reduccion: {}; {} piezas sueltas quitadas",
        out.curves,
        p.radius,
        p.voxel,
        p.blend,
        p.mode,
        opts.refine.rounds,
        opts.refine.smooth_iters,
        opts.refine.organic_iters,
        opts.refine.reduction,
        out.loose_removed
    );
    println!(
        "tiempos: voronoi {:.2}s, tubos+suavizado {:.2}s, total {:.2}s",
        out.t_voronoi,
        out.t_total - out.t_voronoi,
        out.t_total
    );
    if args.iter().any(|a| a == "--stats") {
        println!("{}", stats::compute(&out.mesh, true));
    } else {
        print_stats(&out.mesh);
    }
    Ok(())
}

fn convert(args: &[String]) -> std::io::Result<()> {
    let (input, output) = (Path::new(&args[0]), Path::new(&args[1]));
    let mut m = io::load(input)?;
    if args.iter().any(|a| a == "--seeds") {
        let n: usize = opt(args, "--seeds", presets::DEFAULT_CELLS)?;
        let t = Instant::now();
        m = mesh::ensure_resolution(m, n, pipeline::MAX_SUBDIVIDED_FACES);
        println!("Subdividida en {:.2}s", t.elapsed().as_secs_f64());
    }
    io::save(&m, output)?;
    println!("{} -> {}", input.display(), output.display());
    print_stats(&m);
    Ok(())
}
