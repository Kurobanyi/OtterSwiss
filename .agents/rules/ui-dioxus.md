# Reglas de src/ui
- Ningún texto visible hardcodeado: va en ui/i18n/ (un archivo por vista)
- Colores y espaciados salen de theme.rs, nunca valores sueltos
- Antes de crear un componente, revisa ui/components/
- La UI no llama a APIs de Windows directamente: solo a funciones de core/
- Tareas largas con task.rs y progress, sin bloquear la UI