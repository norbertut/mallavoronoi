//! Cronometro que tambien compila para el navegador: en WebAssembly
//! (wasm32-unknown-unknown) no hay reloj del sistema y `Instant::now()`
//! provocaria un fallo; ahi siempre devuelve 0 y el tiempo lo mide la web.

#[cfg(not(target_arch = "wasm32"))]
pub struct Timer(std::time::Instant);

#[cfg(target_arch = "wasm32")]
pub struct Timer;

impl Timer {
    pub fn start() -> Timer {
        #[cfg(not(target_arch = "wasm32"))]
        return Timer(std::time::Instant::now());
        #[cfg(target_arch = "wasm32")]
        return Timer;
    }

    /// Segundos desde `start` (0 en WebAssembly).
    pub fn secs(&self) -> f64 {
        #[cfg(not(target_arch = "wasm32"))]
        return self.0.elapsed().as_secs_f64();
        #[cfg(target_arch = "wasm32")]
        return 0.0;
    }
}
