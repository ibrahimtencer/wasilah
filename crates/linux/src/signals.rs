fn quitting() -> libc::sigset_t {
    unsafe {
        let mut set = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        libc::sigaddset(&mut set, libc::SIGINT);
        libc::sigaddset(&mut set, libc::SIGTERM);
        set
    }
}

pub fn block() {
    //must run before any thread starts, so every thread inherits the mask and the signals wait for the thread below
    unsafe {
        libc::pthread_sigmask(libc::SIG_BLOCK, &quitting(), std::ptr::null_mut());
    }
}

pub fn unblock() {
    //for a child about to run another program, which would otherwise inherit the blocked signals and ignore them
    unsafe {
        libc::pthread_sigmask(libc::SIG_UNBLOCK, &quitting(), std::ptr::null_mut());
    }
}

pub fn wait(quit: impl Fn() + Send + 'static) {
    //calls back when SIGINT or SIGTERM arrives, so the program can quit cleanly
    std::thread::spawn(move || {
        let mut signal = 0;
        unsafe {
            libc::sigwait(&quitting(), &mut signal);
        }
        quit();
    });
}
