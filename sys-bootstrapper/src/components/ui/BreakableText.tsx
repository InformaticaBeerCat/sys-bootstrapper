import { Fragment } from 'react'

/**
 * Texto que puede llevar rutas largas ("/home/usuario/.../archivo.sql"): una
 * ruta es una sola palabra sin espacios y se saldría de su caja. Se agrega un
 * punto de corte (<wbr>) después de cada separador, para que salte de línea
 * entre carpetas y no en medio de un nombre. Si un solo tramo sigue sin caber,
 * el CSS (overflow-wrap: anywhere) lo corta igual.
 */
export function BreakableText({ text }: { text: string }) {
  // Sin lookbehind en la regex: WebKit anterior a Safari 16.4 no lo soporta y
  // la app no cargaría en un macOS viejo.
  const parts = text.replace(/[/\\]/g, '$&\u0000').split('\u0000')
  if (parts.length === 1) return <>{text}</>
  return (
    <>
      {parts.map((part, index) => (
        <Fragment key={index}>
          {part}
          {index < parts.length - 1 && <wbr />}
        </Fragment>
      ))}
    </>
  )
}
