export default function HomePage() {
  return (
    <>
      <header className="site-header">
        <div className="wrap">
          <a className="brand" href="#top">
            <span className="mark" aria-hidden="true" />
            Sandbox Manager
          </a>
          <nav>
            <a href="#sandbox">Sandbox</a>
            <a href="#hyperv">Hyper-V</a>
            <a href="#keep">Saved data</a>
            <a href="#get">Get the app</a>
          </nav>
        </div>
      </header>

      <main id="top">
        <section className="wrap hero">
          <div>
            <p className="eyebrow">Windows desktop</p>
            <h1>Profiles for Sandbox and Hyper-V, in one window.</h1>
            <p className="lede">
              Sandbox Manager keeps a list of isolated environments, launches them with the
              settings you saved, and leaves Desktop, documents, and Chrome data on the host
              when you stop a Sandbox.
            </p>
            <div className="actions">
              <a className="button primary" href="#get">
                Download the exe
              </a>
              <a className="button secondary" href="#sandbox">
                See what it controls
              </a>
            </div>
          </div>
          <div className="window" aria-hidden="true">
            <div className="window-bar">
              <span />
              <span />
              <span />
            </div>
            <div className="window-body">
              <div className="list">
                <div className="row active">
                  <strong>Build lab</strong>
                  <p>Sandbox · 4096 MB</p>
                  <span className="badge">Running</span>
                </div>
                <div className="row">
                  <strong>Win11-dev</strong>
                  <p>Hyper-V · 8192 MB</p>
                  <span className="badge off">Stopped</span>
                </div>
              </div>
              <div className="detail">
                <strong>Build lab</strong>
                <p>LAN isolation, clipboard lock, and a GitHub repo on the desktop.</p>
                <p style={{ marginTop: 12 }}>Stop keeps the saved folder. Delete is a separate button.</p>
              </div>
            </div>
          </div>
        </section>

        <section className="section" id="sandbox">
          <div className="wrap">
            <h2>Windows Sandbox</h2>
            <p>
              Each profile is a `.wsb` configuration plus the options you edit in the app. Start
              launches `WindowsSandbox.exe`. The executable asks for administrator rights.
            </p>
            <div className="grid">
              <article className="card">
                <h3>Resources</h3>
                <p>Memory from 2048 MB to 16384 MB, with an optional virtual GPU.</p>
              </article>
              <article className="card">
                <h3>Isolation</h3>
                <p>
                  Block outbound LAN ranges `192.168.0.0/16`, `10.0.0.0/8`, and `172.16.0.0/12`
                  while leaving internet on. Lock the clipboard, enable Protected Client, or turn
                  off the microphone and camera.
                </p>
              </article>
              <article className="card">
                <h3>First-run setup</h3>
                <p>
                  Optionally install Chrome and download a GitHub repo onto the desktop. Later
                  launches reuse the copy already stored on the host.
                </p>
              </article>
            </div>
          </div>
        </section>

        <section className="section" id="hyperv">
          <div className="wrap">
            <h2>Hyper-V stays where Windows put it</h2>
            <div className="split">
              <article className="panel">
                <h3>Sync, start, stop</h3>
                <p>
                  Sync reads `Get-VM` into the same list. Start and Stop call `Start-VM` and
                  `Stop-VM -TurnOff`. Status refreshes about every 3 seconds.
                </p>
              </article>
              <article className="panel">
                <h3>Delete does not remove the VM</h3>
                <p>
                  Removing a Hyper-V profile deletes the row in this app. The virtual machine and
                  its disks stay on the host. There is no `Remove-VM` call.
                </p>
              </article>
            </div>
          </div>
        </section>

        <section className="section" id="keep">
          <div className="wrap">
            <h2>Stop is not a wipe</h2>
            <p>
              Windows Sandbox discards its guest system disk when the window closes. Sandbox
              Manager maps a host folder, `sandbox_data`, back in on the next launch.
            </p>
            <div className="note">
              <strong>Kept until you ask to delete it.</strong>
              <p>
                Desktop, Documents, Downloads, the Chrome profile, and a cached Chrome install
                survive Stop. Shared-folder settings, RAM, and security options stay in
                `sandbox_manager.db`. Use Delete saved data or Delete profile when you want those
                gone.
              </p>
            </div>
            <div className="grid">
              <article className="card">
                <h3>Stop</h3>
                <p>Ends `WindowsSandbox.exe` and `WindowsSandboxClient.exe` only. `vmmem` is never killed.</p>
              </article>
              <article className="card">
                <h3>Delete saved data</h3>
                <p>Removes the host folder for that profile. The profile settings remain.</p>
              </article>
              <article className="card">
                <h3>Delete profile</h3>
                <p>Removes the SQLite record, its logs, shared folders, and the saved Sandbox data.</p>
              </article>
            </div>
          </div>
        </section>

        <section className="section" id="get">
          <div className="wrap">
            <h2>Get the executable</h2>
            <p>
              The desktop app is Rust. GitHub Actions builds `sandbox-manager.exe` on Windows and
              uploads it on each run. A version tag such as `v0.1.0` also publishes a GitHub Release.
            </p>
            <pre>{`cargo build --release
# target\\release\\sandbox-manager.exe`}</pre>
            <p>
              Local builds need the MSVC Rust toolchain and the Windows SDK. The release profile
              uses link-time optimization and strips symbols so the file stays small.
            </p>
          </div>
        </section>
      </main>

      <footer>
        <div className="wrap">Sandbox Manager · Rust desktop app · Introduction site for Vercel</div>
      </footer>
    </>
  );
}
