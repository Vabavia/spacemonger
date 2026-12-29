thread_local! {static LANGUAGE:std::cell::Cell<usize>=const{std::cell::Cell::new(0)};}
pub fn set(i: usize) {
    LANGUAGE.set(i)
}
pub fn tr(key: &str) -> &str {
    let n = LANGUAGE.get();
    if n == 0 {
        return key;
    }
    if n == 2 && key == "Системные цвета" {
        return "Windows Colours";
    }
    let (en, fr) = match key {
        "Открыть" => ("Open", "Ouvrir"),
        "Открыть…" => ("Open…", "Ouvrir…"),
        "Обновить" => ("Rescan", "Actualiser"),
        "Вся карта" => ("Zoom full", "Vue globale"),
        "Приблизить" => ("Zoom in", "Agrandir"),
        "На уровень выше" => ("Zoom out", "Remonter"),
        "Свободно" => ("Free Space", "Espace libre"),
        "Система" => ("System", "Système"),
        "В корзину" => ("Delete", "Corbeille"),
        "В корзину…" => ("Move to Trash…", "Mettre à la corbeille…"),
        "Дерево" => ("Tree", "Arborescence"),
        "По типам" => ("By file type", "Par type"),
        "Настройки" => ("Settings", "Réglages"),
        "О программе" => ("About", "À propos"),
        "Путь" => ("Full path", "Chemin"),
        "Имя" => ("Name", "Nom"),
        "Размер" => ("Size", "Taille"),
        "Дата" => ("Date", "Date"),
        "Атрибуты" => ("Attributes", "Attributs"),
        "Значок и тип" => ("Icon and kind", "Icône et type"),
        "Тёмная тема" => ("Dark mode", "Mode sombre"),
        "Карта" => ("File layout", "Disposition"),
        "Плотность" => ("Density", "Densité"),
        "Минимальная" => ("Too few files", "Très faible"),
        "Очень низкая" => ("Very few files", "Faible"),
        "Обычная" => ("Normal", "Normale"),
        "Высокая" => ("Lots of files", "Élevée"),
        "Очень высокая" => ("Very many files", "Très élevée"),
        "Максимальная" => ("Too many files", "Maximale"),
        "Сверхплотная" => ("Extra dense", "Extra dense"),
        "Гориз. / вертик." => ("Horizontal / vertical", "Horizontal / vertical"),
        "Радуга" => ("Rainbow", "Arc-en-ciel"),
        "Пастель" => ("Muted", "Pastel"),
        "Системные цвета" => ("Windows Colors", "Couleurs système"),
        "Белый" => ("White", "Blanc"),
        "Светло-серый" => ("Light gray", "Gris clair"),
        "Тёмно-серый" => ("Dark gray", "Gris foncé"),
        "Красный" => ("Red", "Rouge"),
        "Оранжевый" => ("Orange", "Orange"),
        "Жёлтый" => ("Yellow", "Jaune"),
        "Зелёный" => ("Green", "Vert"),
        "Бирюзовый" => ("Aqua", "Turquoise"),
        "Синий" => ("Blue", "Bleu"),
        "Фиолетовый" => ("Violet", "Violet"),
        "Файлы" => ("Files", "Fichiers"),
        "Папки" => ("Folders", "Dossiers"),
        "Рамка при наведении" => ("Show rollover boxes", "Surbrillance au survol"),
        "Анимация переходов" => ("Animated zoom", "Zoom animé"),
        "Имя при наведении" => ("File name tips", "Afficher le nom"),
        "Сведения" => ("File info tips", "Informations"),
        "Имя, мс" => ("Name delay, ms", "Délai du nom, ms"),
        "Сведения, мс" => ("Info delay, ms", "Délai des infos, ms"),
        "Запоминать положение окна" => {
            ("Remember window position", "Mémoriser la position")
        }
        "Запретить удаление" => {
            ("Disable Delete command", "Désactiver la suppression")
        }
        "Сканировать заново после удаления" => {
            ("Auto rescan on delete", "Actualiser après suppression")
        }
        "Сбросить настройки" => ("Reset settings", "Réinitialiser"),
        "Свойства" => ("Properties", "Propriétés"),
        "Запустить / открыть" => ("Run / Open", "Lancer / Ouvrir"),
        "✓ Свободно" => ("✓ Free Space", "✓ Espace libre"),
        "Копировать путь" => ("Copy path", "Copier le chemin"),
        "Отмена" => ("Cancel", "Annuler"),
        "Отменить" => ("Cancel", "Annuler"),
        "Переместить в корзину?" => {
            ("Move to Trash?", "Mettre à la corbeille ?")
        }
        "Переместить в корзину" => ("Move to Trash", "Mettre à la corbeille"),
        "Будет перемещена вся папка, включая непрочитанные элементы." => {
            (
                "The entire folder will be moved, including unread items.",
                "Le dossier entier sera déplacé, y compris les éléments non lus.",
            )
        }
        "Поиск во вложенных папках" => (
            "Search files and folders",
            "Rechercher des fichiers et dossiers",
        ),
        "Карта диска" => ("Disk map", "Carte du disque"),
        "Перетащите папку сюда или выберите том" => (
            "Drop a folder here or select a volume",
            "Déposez un dossier ou sélectionnez un volume",
        ),
        "Нет данных ненулевого размера" => {
            ("No non-empty files", "Aucun fichier non vide")
        }
        "Открыть диск или папку" => {
            ("Open drive or folder", "Ouvrir un disque ou un dossier")
        }
        "Тома" => ("Volumes", "Volumes"),
        "Путь к папке или перетащите её в окно" => (
            "Enter a folder path or drop it here",
            "Saisissez le chemin ou déposez le dossier",
        ),
        "Сканирование" => ("Scanning", "Analyse"),
        "Сканировать" => ("Scan", "Analyser"),
        "Сканирование прервано" => ("Scan interrupted", "Analyse interrompue"),
        "Путь изменился. Обновите карту." => (
            "Path has changed. Rescan.",
            "Le chemin a changé. Actualisez.",
        ),
        "Расширение" => ("Extension", "Extension"),
        "Пакет приложения" => ("Application bundle", "Paquet d’application"),
        "Видео" => ("Video", "Vidéos"),
        "Изображения" => ("Pictures", "Images"),
        "Аудио" => ("Music", "Musique"),
        "Документы" => ("Documents", "Documents"),
        "Архивы и образы" => ("Archives and disk images", "Archives et images disque"),
        "Программы" => ("Programs", "Programmes"),
        "Прочее" => ("Other", "Autres"),
        _ => return key,
    };
    if n == 3 {
        fr
    } else {
        en
    }
}
