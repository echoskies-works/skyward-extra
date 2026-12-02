//! What the pages show and the user changes, all in one place.

use super::*;

/// The sound the timer's end makes until another is chosen: the one the
/// ramdisk carries and `sfx.toml` names 恋爱裁判.
pub const DEFAULT_TIMER_SOUND: &str = "love_trial";

/// The wallpapers a ramdisk without a names file still draws: the pages
/// have always read these two files. Only a ramdisk carrying no names at
/// all falls back to them; otherwise the first name the file writes is the
/// default, so changing its order changes the starting picture.
pub const DEFAULT_DESK_WALLPAPER: &str = "starsky";
pub const DEFAULT_LOCK_WALLPAPER: &str = "night";
pub const DEFAULT_RING: &str = "love_trial";
pub const DEFAULT_NOTIFICATION: &str = "basic";

/// Choices the pages show and the user changes, and where installing
/// stands.
#[derive(Clone, Debug, PartialEq)]
pub struct State {
    /// The language the pages speak.
    pub lang: Lang,
    /// The language was chosen on the language page, now or at an earlier
    /// start, where otherwise it is the one the system names.
    pub language_chosen: bool,
    pub dark: bool,
    pub brightness: f32,
    /// How long the screen stays on with nothing touched, by its place in
    /// [`SCREEN_OFF`].
    pub screen_off: usize,
    /// The clock and the times on the pages keep the time zone the
    /// installed system is set to, where that is known.
    pub follow_system_zone: bool,
    /// The time zone chosen on its pages, by its place in [`TIME_ZONES`],
    /// which the clock keeps while the system's is not followed or not
    /// known.
    pub time_zone: usize,
    /// The time zone the installed system is set to, as far as it is
    /// known: read from the data partition once it opens, and until then
    /// the one read at an earlier start, or the one the system is built to
    /// start in.
    pub system_zone: Option<SystemZone>,
    /// The time, in Unix seconds and to the minute, at which the time zone
    /// pages tell how far each zone is from UTC.
    pub now: i64,
    pub vibrate: bool,
    /// How strongly the motor taps, from 0 at the slider's left end to 1
    /// at its right.
    pub vibration: f32,
    /// The volume keys move the light from control to control when on, and
    /// turn the volume up and down when off. Off by default: almost nobody
    /// steers with them here. Turned on in Settings by whoever wants it.
    /// The power menu is always reachable — a short press takes the lit
    /// control, a long press brings the menu, and the two-key chords work
    /// whichever way the keys are set. Fastboot is its own exception: it
    /// always takes the keys, whatever this says.
    pub volume_keys: bool,
    /// The system volume (the ringtone and the sound effects), in steps of
    /// a fifteen-step span.
    pub system_volume: u8,
    /// The media volume (the apps and the music), in steps of the same
    /// fifteen-step span.
    pub media_volume: u8,
    /// The panel has the media volume in hand: its track is the accent and
    /// the system one grey, the other way round once a finger moves the
    /// system one.
    pub volume_media: bool,
    /// The phone is set silent. Nothing sounds either way yet: it is what
    /// the panel's switch shows.
    pub muted: bool,
    /// A computer connected over USB is offered internal storage.
    pub file_transfer: bool,
    pub reboot: usize,
    /// What the wipe page has chosen, by place in [`WIPES`].
    pub wipe: [bool; WIPES.len()],
    /// The phone has a cache partition, which the wipe page then offers.
    pub cache_partition: bool,
    /// How many folders of its own the phone keeps logs in on the data
    /// partition, which erasing the logs takes in.
    pub phone_logs: usize,
    pub pattern: Vec<usize>,
    /// How far the swipe-to-confirm knob is dragged, 0 to 1.
    pub confirm: f32,
    /// Which page of the desktop's icons is showing, counted from the left.
    /// The icons past one screen's worth wait on the pages to its right, as
    /// a phone's desktop turns sideways rather than scrolling down.
    pub desk_page: usize,
    /// How far the desktop has been pulled towards the page beside it, in
    /// pixels: negative while a finger drags the icons leftwards.
    pub desk_drag: f32,
    /// How far the desktop's icons have risen, as a share of the screen's
    /// height, while a finger pulls them up from the glass: the wallpaper
    /// stays where it is and darkens instead, leaving the band at the foot
    /// where the cards of a background would stand. Nought at rest, and
    /// never past [`crate::pages::DESK_LIFT`].
    pub desk_lift: f32,
    pub install: Install,
    /// Where the package being installed comes from.
    pub source: Source,
    /// The name of the file being installed, when it is one on the phone.
    pub package_name: Option<String>,
    /// What the install script last run showed, its latest lines.
    pub script_output: Vec<String>,
    /// A zip's install script runs only if the zip was signed with one of
    /// the phone's update keys.
    pub check_signature: bool,
    /// The phone keeps its recovery in a partition of each slot, which the
    /// install page then offers to keep Skyward in.
    pub recovery_partitions: bool,
    /// Skyward goes back into the recovery partitions an install writes
    /// over.
    pub keep_recovery: bool,
    /// How Skyward went back into the recovery partitions the install
    /// wrote over, where it did.
    pub reflash: Option<Reflash>,
    /// The mount page's partitions, as the runtime last read them, or why
    /// it could not.
    pub mounts: Result<Vec<MountRow>, String>,
    pub mount_failure: Option<MountFailure>,
    /// Which of [`BACKUP_PARTS`] a backup takes.
    pub backup: [bool; 5],
    /// Where a backup goes.
    pub backup_to: Place,
    pub compress: bool,
    pub verify: bool,
    /// The backups found, newest first, those that cannot be read last.
    pub backups: Vec<BackupEntry>,
    /// The backup the restore page shows, as it was found, and which of its
    /// parts to restore.
    pub restore: Option<(BackupEntry, [bool; 5])>,
    /// Backing up or restoring under way, or how it last ended.
    pub backup_job: Option<BackupJob>,
    /// Which logs to export: the recovery's, the kernel's.
    pub logs: [bool; 2],
    /// Where the logs go: 0 for the temporary folder, 1 for internal
    /// storage.
    pub logs_to: usize,
    /// What the phone's boot control holds of the slots, as the runtime
    /// last read it for the slot or reboot page, or why it could not.
    pub boot_slots: Option<Result<BootSlots, String>>,
    /// The slot picked on the slot page to start next; with none picked,
    /// the page shows the one the boot control starts next.
    pub next_slot: Option<Slot>,
    /// The phone has what a second system needs: boot and init_boot
    /// partitions in both slots, which a switch writes, and recovery
    /// partitions apart from them, which keep Skyward through it.
    pub dual_boot: bool,
    /// The systems, as the runtime last read them, or why it could not;
    /// none until it has.
    pub systems: Option<Result<Overview, String>>,
    /// The system picked on the systems page to start next; with none
    /// picked, the page shows the one that starts.
    pub system_pick: Option<Who>,
    /// Work on the systems under way.
    pub systems_work: Option<SystemsWork>,
    /// Why the second system's start stopped, as its first program told
    /// it, which the systems page shows.
    pub system_notice: Option<String>,
    /// Where the data partition stands, and what is typed at the screen
    /// lock its users' own files wait on.
    pub data: Data,
    pub code: String,
    /// What is typed in the search field.
    pub search: String,
    /// The on-screen keyboard's layer.
    pub layer: Layer,
    /// The key of the on-screen keyboard, or the choice of a list open over
    /// the page, a finger holds down.
    pub held: Option<Action>,
    /// The folder the file manager shows.
    pub files: Folder,
    /// The folder of internal storage a file to install is chosen in, its
    /// path from the top of the storage.
    pub storage: Folder,
    /// The USB drive plugged in, as the runtime last found it, and the
    /// folder of it a file to install is chosen in, its path from the top
    /// of the drive.
    pub usb_drive: Option<UsbDrive>,
    pub drive: Folder,
    /// The entry the file page describes.
    pub file: Option<FileRow>,
    pub fastboot: Fastboot,
    pub erase: Erase,
    pub asked: Asked,
    /// The entry picked to copy or move, while a folder for it is looked
    /// for.
    pub clip: Option<Clip>,
    /// What is typed as an entry's new name.
    pub new_name: String,
    /// The text file the editor page shows, as typed so far.
    pub editor: Option<Editor>,
    /// Deleting the entry the file page shows, or the backup the restore
    /// page shows, was asked for; a swipe confirms it.
    pub asking_delete: bool,
    /// A copy or move waiting on what to do with the names taken where it
    /// goes, and those names.
    pub clash: Option<(Clip, String, Vec<String>)>,
    /// Work on files under way, or how it last ended.
    pub job: Option<FileJob>,
    /// Giving the data partition's files their SELinux labels under way, or
    /// how it last ended.
    pub relabel: Option<RelabelJob>,
    /// The filesystem page's partitions, as the runtime last read them, or
    /// why it could not; none until it has.
    pub filesystems: Option<Result<Vec<FsRow>, String>>,
    /// Which of them the page for one shows, and what it is to do to it:
    /// a repair, which leaves what it holds as it is, until another is
    /// chosen.
    pub fs_chosen: usize,
    pub fs_action: FsAction,
    /// Work on whole partitions under way, or how it last ended.
    pub part_work: Option<PartWork>,
    /// Where an update the system installed stands, as the runtime last
    /// read it.
    pub update: Standing,
    /// The WLAN, as the runtime last told it; none on a phone whose WLAN the
    /// recovery does not bring up.
    pub wlan: Option<Wlan>,
    /// The network the password page is for, and what is typed there.
    pub joining: Option<Network>,
    /// The network the details page is of, as it was found.
    pub details: Option<Network>,
    /// The network the page that adds one is adding.
    pub adding: Option<Adding>,
    /// The password typed on the password page or the page that adds a
    /// network, and whether it shows.
    pub password: String,
    pub show_password: bool,
    /// The phone maker's update server is known, and the update page asks
    /// it.
    pub update_server: bool,
    pub check: Check,
    pub have: Have,
    /// Downloading the newest system's full package, or how that last
    /// ended.
    pub download: Option<DownloadJob>,
    pub skyward_check: SkywardCheck,
    /// Updating Skyward, or how that last ended.
    pub skyward_job: Option<SkywardJob>,
    /// How fast data went over the network joined in the last second.
    pub traffic: Traffic,
    /// The calculator's sum, as the keys last left it.
    pub calc: Calc,
    /// Which of the calculator's two faces the page shows. Kept apart from
    /// the sum itself because the keys rewrite the sum whole: clearing it
    /// puts the figures back to nothing and must not turn the page.
    pub calc_face: CalcFace,
    /// Which of the player's two faces the page shows: the songs, or the one
    /// being played.
    pub music_face: MusicFace,
    /// Which shelf the player's list looks at: every song, or the albums,
    /// the artists or the folders it keeps them by.
    pub music_filter: MusicFilter,
    /// Which of the tasks page's three faces the page shows: the processes,
    /// the services or the performance.
    pub tasks_face: TasksFace,
    /// What the performance face reads off the phone: the processor's use,
    /// its cores' clocks and its warmth, sampled while that face shows.
    pub perf: skyward_info::perf::Reading,
    /// Which of the Aether store's three faces the page shows: the front,
    /// everything it lists, or what the phone already has.
    pub store_face: StoreFace,
    /// The clock's own state: which of its two faces the page shows.
    pub clock: Clock,
    /// The sound the timer's end makes: the key of one of the sounds the
    /// ramdisk carries, [`DEFAULT_TIMER_SOUND`] until another is chosen.
    pub timer_sound: String,
    /// The clock ticks as it runs.
    pub clock_ticking: bool,
    /// The ticking goes on with the clock's page left behind.
    pub clock_ticking_background: bool,
    /// The wallpapers' names in the two languages the pages speak, read
    /// from the ramdisk: the「个性化选项」page shows the one in use by
    /// them.
    pub wallpaper_names: skyward_config::WallpaperNames,
    /// The names of the ring and of the notification in the two languages
    /// the pages speak, read from the ramdisk beside the wallpapers' own:
    /// the「个性化选项」page shows the ones in use by them.
    pub sound_names: skyward_config::SoundNames,
    /// Which wallpaper each place shows, by its key in the ramdisk's table.
    /// Empty means no choice was made: the names file's first entry is the
    /// one drawn, and stays the default as long as no choice is saved. A
    /// set key is a real choice, kept in the settings file across restarts.
    pub desk_wallpaper: String,
    pub lock_wallpaper: String,
    /// Which sound the phone plays for a ring and a notification, by its key
    /// in the ramdisk's table. Also held ready for the picker to come.
    pub ring_sound: String,
    pub notification_sound: String,
    /// The home page's arrangement: which entries are shown, in what order
    /// and under which headings. Held here rather than read at every draw;
    /// the page that changes it writes the file and keeps this in step.
    pub home: crate::rechome::Rechome,
    /// The entry in hand on the arrangement page and the place it would be
    /// let go into. `None` when nothing is in hand; the page leaves the
    /// entry out of the list while it is carried, so the rows close up
    /// under the finger, and marks where it would land.
    pub home_held: Option<HomeHeld>,
}

/// An entry taken up by a long hold: the name it is kept under, and the
/// group and place on the page it would be let go into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HomeHeld {
    pub id: &'static str,
    pub to: (usize, usize),
}

impl Default for State {
    fn default() -> Self {
        State {            lang: Lang::Hans,
            language_chosen: false,
            dark: false,
            brightness: SLIDER_START,
            // Two minutes.
            screen_off: 3,
            follow_system_zone: true,
            time_zone: listed(FIRST_ZONE).expect("the first zone is one listed"),
            system_zone: None,
            now: 0,
            vibrate: true,
            vibration: SLIDER_START,
            // Off, so the volume keys work the volume and the power menu
            // can always be held: steering the light with them is opt-in.
            volume_keys: false,
            system_volume: 8,
            media_volume: 8,
            // The media one is the one shown in hand until a finger says
            // otherwise.
            volume_media: true,
            muted: false,
            file_transfer: true,
            reboot: 0,
            wipe: [false; WIPES.len()],
            cache_partition: false,
            phone_logs: 0,
            pattern: Vec::new(),
            confirm: 0.0,
            desk_page: 0,
            desk_drag: 0.0,
            desk_lift: 0.0,
            install: Install::Idle,
            source: Source::Computer,
            package_name: None,
            script_output: Vec::new(),
            check_signature: false,
            recovery_partitions: false,
            keep_recovery: true,
            reflash: None,
            mounts: Ok(Vec::new()),
            mount_failure: None,
            backup: [true, true, false, false, true],
            backup_to: Place::Storage,
            compress: false,
            verify: true,
            backups: Vec::new(),
            restore: None,
            backup_job: None,
            logs: [true, true],
            logs_to: 0,
            boot_slots: None,
            next_slot: None,
            dual_boot: false,
            systems: None,
            system_pick: None,
            systems_work: None,
            system_notice: None,
            data: Data::Closed,
            code: String::new(),
            search: String::new(),
            layer: Layer::Letters,
            held: None,
            files: Folder::new("/"),
            storage: Folder::new(""),
            usb_drive: None,
            drive: Folder::new(""),
            file: None,
            fastboot: Fastboot { running: false, link: UsbLink::Unplugged },
            erase: Erase::default(),
            asked: Asked::default(),
            clip: None,
            new_name: String::new(),
            editor: None,
            asking_delete: false,
            clash: None,
            job: None,
            relabel: None,
            filesystems: None,
            fs_chosen: 0,
            fs_action: FsAction::Repair,
            part_work: None,
            update: Standing::None,
            wlan: None,
            joining: None,
            details: None,
            adding: None,
            password: String::new(),
            show_password: false,
            update_server: false,
            check: Check::Idle,
            have: Have::Nothing,
            download: None,
            skyward_check: SkywardCheck::Idle,
            skyward_job: None,
            traffic: Traffic::default(),
            calc: Calc::default(),
            calc_face: CalcFace::Sum,
            music_face: MusicFace::List,
            music_filter: MusicFilter::All,
            tasks_face: TasksFace::Process,
            perf: skyward_info::perf::Reading::default(),
            store_face: StoreFace::Home,
            clock: Clock::default(),
            timer_sound: DEFAULT_TIMER_SOUND.to_string(),
            clock_ticking: true,
            clock_ticking_background: false,
            wallpaper_names: skyward_config::WallpaperNames::default(),
            sound_names: skyward_config::SoundNames::default(),
            desk_wallpaper: String::new(),
            lock_wallpaper: String::new(),
            ring_sound: DEFAULT_RING.to_string(),
            notification_sound: DEFAULT_NOTIFICATION.to_string(),
            home: crate::rechome::Rechome::of(&crate::rechome::HOME_ENTRIES),
            home_held: None,
        }
    }
}

impl State {
    /// The wallpaper key a place actually draws with. A saved choice wins;
    /// with none saved the first name in the file is the default, and only
    /// a ramdisk with no names at all falls back to the built-in file.
    pub fn wallpaper_key(&self, desk: bool) -> &str {
        let chosen = if desk { &self.desk_wallpaper } else { &self.lock_wallpaper };
        if !chosen.is_empty() {
            return chosen;
        }
        self.wallpaper_names.first(desk).unwrap_or(if desk {
            DEFAULT_DESK_WALLPAPER
        } else {
            DEFAULT_LOCK_WALLPAPER
        })
    }

    /// The key of the on-screen keyboard a finger holds down.
    pub fn key_held(&self) -> Option<Cap> {
        match self.held {
            Some(Action::Type(cap)) => Some(cap),
            _ => None,
        }
    }

    /// The folder the list on page `screen` shows: the file manager's, or
    /// a place's to choose a file to install in.
    pub fn folder(&self, screen: Screen) -> &Folder {
        match screen {
            Screen::Files => &self.files,
            Screen::Choose(Place::Storage) => &self.storage,
            Screen::Choose(Place::UsbDrive) => &self.drive,
            other => unreachable!("{other:?} lists no folder"),
        }
    }

    pub(super) fn folder_mut(&mut self, screen: Screen) -> &mut Folder {
        match screen {
            Screen::Files => &mut self.files,
            Screen::Choose(Place::Storage) => &mut self.storage,
            Screen::Choose(Place::UsbDrive) => &mut self.drive,
            other => unreachable!("{other:?} lists no folder"),
        }
    }

    /// Whether the files of `place` can be read: internal storage once it
    /// is open, a USB drive once the runtime shows it.
    pub fn place_open(&self, place: Place) -> bool {
        match place {
            Place::Storage => self.data.storage_open(),
            Place::UsbDrive => self.usb_drive == Some(UsbDrive::Shown),
        }
    }

    /// Whether a network is joined and has given an address.
    pub fn online(&self) -> bool {
        matches!(&self.wlan, Some(Wlan { joined: Some(j), .. }) if matches!(j.stage, Joining::Connected(_)))
    }

    /// The newest system the update server told of.
    pub fn newest(&self) -> Option<&Release> {
        match &self.check {
            Check::Answered(Some(r)) => Some(r),
            _ => None,
        }
    }

    /// Whether the full package is being downloaded.
    pub fn downloading(&self) -> bool {
        self.download.as_ref().is_some_and(|d| d.outcome.is_none())
    }

    /// Skyward's newest release, as GitHub told of it.
    pub fn skyward_newest(&self) -> Option<&Newest> {
        match &self.skyward_check {
            SkywardCheck::Answered(n) => Some(n),
            _ => None,
        }
    }

    /// Whether Skyward is being updated.
    pub fn updating_skyward(&self) -> bool {
        self.skyward_job.as_ref().is_some_and(|j| j.outcome.is_none())
    }

    /// Whether the phone has the page `screen`: the WLAN page where the
    /// recovery brings the phone's WLAN up, and updating Skyward where the
    /// phone also keeps its recovery in a partition of each slot.
    pub fn offers(&self, screen: Screen) -> bool {
        match screen {
            Screen::Wlan => self.wlan.is_some(),
            Screen::SkywardUpdate => self.wlan.is_some() && self.recovery_partitions,
            Screen::Systems => self.dual_boot,
            _ => true,
        }
    }
}
