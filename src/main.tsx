import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";

/**
 * Sin esto, un error de render deja la ventana en blanco y el taller no sabe qué
 * pasó. Muestra el mensaje y deja reintentar sin cerrar la aplicación.
 */
class LimiteDeErrores extends React.Component<
  { children: React.ReactNode },
  { error: Error | null }
> {
  state: { error: Error | null } = { error: null };

  static getDerivedStateFromError(error: Error) {
    return { error };
  }

  render() {
    if (this.state.error) {
      return (
        <div className="pantalla-error">
          <h1>Algo se rompió en esta pantalla</h1>
          <p>Los datos guardados están bien. Probá de nuevo o cambiá de sección.</p>
          <pre>{this.state.error.message}</pre>
          <button className="btn btn-primario" onClick={() => this.setState({ error: null })}>
            Reintentar
          </button>
        </div>
      );
    }
    return this.props.children;
  }
}

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <LimiteDeErrores>
      <App />
    </LimiteDeErrores>
  </React.StrictMode>,
);
