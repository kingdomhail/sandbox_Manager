export default function HomePage() {
  return (
    <>
      <header className="site-header">
        <div className="wrap bar">
          <a className="brand" href="#top">
            <img className="mark" src="/mark.png" alt="" width={32} height={32} />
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
          <div className="intro">
            <h1>Profiles for Sandbox and Hyper-V, kept in one window.</h1>
            <p className="lede">
              Save the settings, start the environment, and stop it without throwing away the
              Desktop, documents, and Chrome data you already set up.
            </p>
            <div className="actions">
              <a className="button primary" href="#get">
                Get the executable
              </a>
              <a className="button quiet" href="#keep">
                What Stop keeps
              </a>
            </div>
          </div>

          <div className="window" aria-hidden="true">
            <div className="window-bar">
              <img src="/mark.png" alt="" width={20} height={20} />
              <strong>Sandbox Manager</strong>
              <span className="feature">Sandbox on</span>
            </div>
            <div className="window-body">
              <div className="list">
                <div className="search">Search</div>
                <div className="row active">
                  <strong>Build lab</strong>
                  <p>Sandbox, 4096 MB</p>
                  <span className="badge">Running</span>
                </div>
                <div className="row">
                  <strong>Win11-dev</strong>
                  <p>Hyper-V, 8192 MB</p>
                  <span className="badge off">Stopped</span>
                </div>
              </div>
              <div className="detail">
                <h2>Build lab</h2>
                <p>LAN isolation, clipboard lock, and a repo on the desktop.</p>
                <dl>
                  <div>
                    <dt>RAM</dt>
                    <dd>4096 MB</dd>
                  </div>
                  <div>
                    <dt>Last run</dt>
                    <dd>Today, 14:02</dd>
                  </div>
                </dl>
                <div className="mock-actions">
                  <span className="button primary small">Start</span>
                  <span className="button quiet small">Stop</span>
                  <span className="button quiet small">Save</span>
                </div>
              </div>
            </div>
          </div>
        </section>

        <section className="section" id="sandbox">
          <div className="wrap reading">
            <h2>Windows Sandbox</h2>
            <p>
              Each profile stores a <code>.wsb</code> configuration. Start launches
              Windows Sandbox with those settings. The executable asks for administrator rights.
            </p>
            <div className="spec">
              <div>
                <h3>Resources</h3>
                <p>Memory from 2048 MB to 16384 MB, and an optional virtual GPU.</p>
              </div>
              <div>
                <h3>Isolation</h3>
                <p>
                  Block outbound LAN ranges 192.168.0.0/16, 10.0.0.0/8, and 172.16.0.0/12.
                  Internet stays available. You can also lock the clipboard, enable Protected
                  Client, or turn off the microphone and camera.
                </p>
              </div>
              <div>
                <h3>First launch</h3>
                <p>
                  Optionally install Chrome and download a GitHub repository. Later launches reuse
                  the copy already stored on the host.
                </p>
              </div>
            </div>
          </div>
        </section>

        <section className="section" id="hyperv">
          <div className="wrap reading">
            <h2>Hyper-V stays on the host</h2>
            <div className="pair">
              <p>
                Sync reads the machines Windows already has and puts them in the same list. Start
                and Stop turn that virtual machine on or off. Status refreshes about every 3
                seconds.
              </p>
              <p className="warning">
                Deleting a Hyper-V profile removes only the row in this app. The virtual machine
                and its disks stay where Windows put them.
              </p>
            </div>
          </div>
        </section>

        <section className="section" id="keep">
          <div className="wrap reading">
            <h2>Stop is not a wipe</h2>
            <p>
              Windows Sandbox discards its guest system disk when the window closes. This app maps
              a host folder back in on the next launch, so the files you care about are still there.
            </p>
            <table>
              <thead>
                <tr>
                  <th>Action</th>
                  <th>What changes</th>
                </tr>
              </thead>
              <tbody>
                <tr>
                  <th>Stop</th>
                  <td>
                    Ends the Sandbox window. Desktop, Documents, Downloads, and the Chrome profile
                    stay in <code>sandbox_data</code>. The process <code>vmmem</code> is never
                    killed.
                  </td>
                </tr>
                <tr>
                  <th>Delete saved data</th>
                  <td>Removes that host folder. The profile settings remain.</td>
                </tr>
                <tr>
                  <th>Delete profile</th>
                  <td>Removes the saved record, its logs, shared folders, and the saved Sandbox files.</td>
                </tr>
              </tbody>
            </table>
          </div>
        </section>

        <section className="section" id="get">
          <div className="wrap reading">
            <h2>Get the executable</h2>
            <p>
              The desktop app is Rust. Builds of <code>sandbox-manager.exe</code> are published from
              the GitHub repository. A version tag such as v0.1.0 also creates a release.
            </p>
            <div className="actions">
              <a
                className="button primary"
                href="https://github.com/kingdomhail/sandbox_Manager"
                target="_blank"
                rel="noreferrer"
              >
                View on GitHub
              </a>
              <a
                className="button quiet"
                href="https://github.com/kingdomhail/sandbox_Manager/releases"
                target="_blank"
                rel="noreferrer"
              >
                Releases
              </a>
            </div>
            <pre>
              <code>cargo build --release</code>
            </pre>
            <p className="aside">
              The file is written to <code>target\release\sandbox-manager.exe</code>. A local build
              needs the MSVC toolchain and the Windows SDK.
            </p>
          </div>
        </section>
      </main>

      <footer>
        <div className="wrap bar">
          <span className="brand">
            <img className="mark" src="/mark.png" alt="" width={24} height={24} />
            Sandbox Manager
          </span>
          <p>
            Windows desktop app.{" "}
            <a href="https://github.com/kingdomhail/sandbox_Manager">GitHub</a>
          </p>
        </div>
      </footer>
    </>
  );
}
