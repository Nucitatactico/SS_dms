workspace "DMS - Sistema de Seguimiento de Prácticas de Campo" "Contexto y contenedores del DMS" {

    !identifiers hierarchical

    model {
        !impliedRelationships true

        administrador = person "Administrador de Proyecto" "Líder del proyecto de servicio social." "Persona"
        profesor = person "Profesor Encargado" "Supervisa el avance y la asistencia de los integrantes." "Persona"
        integrante = person "Integrante" "Participante del proyecto de servicio social." "Persona"

        camaraIp = softwareSystem "Cámara IP" "Fuente de detecciones de presencia." "Externo"

        dms = softwareSystem "DMS - Sistema de Seguimiento de Prácticas de Campo" "Gestiona documentos PDF, horarios, asistencia por cámara y reportes de actividad." {

            webApp = container "Web App" "Interfaz de usuario del sistema." "Dioxus" "WebApp"

            apiServer = container "API Server" "Expone los contratos SOA y orquesta los servicios internos en un solo proceso." "Rust, Axum, tokio" "Interno"

            documentService = container "Document Service" "Gestión documental de PDFs con deduplicación por SHA-256." "Módulo Rust" "Interno"
            attendanceService = container "Attendance Service" "Gestión de asistencia y horarios." "Módulo Rust" "Interno"
            reportService = container "Report Service" "Generación y consulta de reportes de actividad." "Módulo Rust" "Interno"
            simulationService = container "Simulation Service" "Simulación pre-campo." "Módulo Rust" "Interno"

            database = container "Base de datos" "Almacena proyectos, documentos (metadatos), horarios, asistencia y reportes." "PostgreSQL 16" "Database"
            fileStorage = container "File Storage" "Almacena los archivos PDF en disco." "Sistema de archivos" "Storage"
        }

        # Personas
        administrador -> dms.webApp "Administra el proyecto, documentos, horarios y reportes" "HTTPS"
        profesor -> dms.webApp "Revisa asistencia, documentos y reportes de actividad" "HTTPS"
        integrante -> dms.webApp "Consulta horarios, sube documentos y registra su actividad" "HTTPS"

        # Frontend -> API
        dms.webApp -> dms.apiServer "Realiza peticiones" "HTTPS"

        # API -> servicios internos
        dms.apiServer -> dms.documentService "Invoca contrato" "Trait Rust"
        dms.apiServer -> dms.attendanceService "Invoca contrato" "Trait Rust"
        dms.apiServer -> dms.reportService "Invoca contrato" "Trait Rust"
        dms.apiServer -> dms.simulationService "Invoca contrato" "Trait Rust"

        # Servicios -> persistencia
        dms.documentService -> dms.database "Lee y escribe metadatos de documentos" "SQL"
        dms.documentService -> dms.fileStorage "Guarda, lee y elimina PDFs" "E/S de archivos"
        dms.attendanceService -> dms.database "Lee y escribe asistencia y horarios" "SQL"
        dms.reportService -> dms.database "Lee y escribe reportes de actividad" "SQL"
        dms.simulationService -> dms.database "Lee datos para la simulación" "SQL"

        # Sistema externo
        camaraIp -> dms.apiServer "Envía detecciones de presencia" "HTTP"
    }

    views {
        systemContext dms "Contexto" {
            include *
            autoLayout
        }

        container dms "Contenedores" {
            include *
            autoLayout
        }

        styles {
            element "Persona" {
                shape Person
                background #08427b
                color #ffffff
            }
            element "Software System" {
                background #1168bd
                color #ffffff
            }
            element "Externo" {
                background #999999
                color #ffffff
            }
            element "Container" {
                background #438dd5
                color #ffffff
            }
            element "WebApp" {
                shape WebBrowser
            }
            element "Interno" {
                background #2e7d32
                color #ffffff
            }
            element "Database" {
                shape Cylinder
                background #6a1b9a
                color #ffffff
            }
            element "Storage" {
                shape Folder
                background #ef6c00
                color #ffffff
            }
        }
    }
}
