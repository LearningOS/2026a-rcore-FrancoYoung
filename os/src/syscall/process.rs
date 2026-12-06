//! Process management syscalls
use crate::task::{change_program_brk, current_task_mmap, current_task_munmap, exit_current_and_run_next, suspend_current_and_run_next};
use crate::mm::{PTEFlags, PageTable, VirtAddr, PhysPageNum};
use crate::task::current_user_token;
use crate::config::PAGE_SIZE;
use crate::timer::get_time_us;
use core::mem::size_of;
#[repr(C)]
#[derive(Debug)]
pub struct TimeVal {
    pub sec: usize,
    pub usec: usize,
}

/// task exits and submit an exit code
pub fn sys_exit(_exit_code: i32) -> ! {
    trace!("kernel: sys_exit");
    exit_current_and_run_next();
    panic!("Unreachable in sys_exit!");
}

/// current task gives up resources for other tasks
pub fn sys_yield() -> isize {
    trace!("kernel: sys_yield");
    suspend_current_and_run_next();
    0
}

fn writable_user_page(
    table: &PageTable,
    addr: usize,
) -> Option<(PhysPageNum, usize)>{
    let va = VirtAddr::from(addr);
    if usize::from(va) != addr {
        return None;
    }

    let pte = table.translate(va.floor())?;
    let required = PTEFlags::V | PTEFlags::U | PTEFlags::W;
    if !pte.flags().contains(required) {
        return None;
    }
    Some((pte.ppn(), va.page_offset()))
}
/// YOUR JOB: get time with second and microsecond
/// HINT: You might reimplement it with virtual memory management.
/// HINT: What if [`TimeVal`] is splitted by two pages ?
pub fn sys_get_time(_ts: *mut TimeVal, _tz: usize) -> isize {
    trace!("kernel: sys_get_time");

    let start = _ts as usize;
    let len = size_of::<TimeVal>();
    let Some(end) = start.checked_add(len - 1) else {
        return -1;
    };

    let table = PageTable::from_token(current_user_token());
    let Some((first_ppn,offset)) = writable_user_page(&table, start) else {
        return -1;
    };
    let Some((last_ppn,last_offset)) = writable_user_page(&table, end) else {
        return -1;
    };

    let us = get_time_us();
    let sec = us / 1_000_000;
    let usec = us % 1_000_000;
    let mut bytes = [0u8;size_of::<TimeVal>()];
    let word = size_of::<usize>();
    bytes[..word].copy_from_slice(&sec.to_ne_bytes());
    bytes[word..].copy_from_slice(&usec.to_ne_bytes());

    let first_len = len.min(PAGE_SIZE - offset);
    first_ppn.get_bytes_array()[offset..offset + first_len]
        .copy_from_slice(&bytes[..first_len]);

    if first_len < len {
        last_ppn.get_bytes_array()[..=last_offset]
            .copy_from_slice(&bytes[first_len..]);
    }
    0
}

/// TODO: Finish sys_trace to pass testcases
/// HINT: You might reimplement it with virtual memory management.
pub fn sys_trace(_trace_request: usize, _id: usize, _data: usize) -> isize {
    trace!("kernel: sys_trace");
    match _trace_request {
        0 => {
            let token = current_user_token();
            let page_table = PageTable::from_token(token);

            let va = VirtAddr::from(_id);
            if usize::from(va) != _id {
                return -1;
            }

            let vpn = va.floor();
            let Some(pte) = page_table.translate(vpn) else {
                return -1;
            };
            let required = PTEFlags::V | PTEFlags::U | PTEFlags::R;
            if !pte.flags().contains(required) {
                return -1;
            }

            let ppn = pte.ppn();
            let offset = va.page_offset();
            let byte = ppn.get_bytes_array()[offset];
            byte as isize
        }
        1 => {
            let token = current_user_token();
            let page_table = PageTable::from_token(token);

            let va = VirtAddr::from(_id);
            if usize::from(va) != _id {
                return -1;
            }
            let vpn = va.floor();
            let Some(pte) = page_table.translate(vpn) else {
                return -1;
            };
            let required = PTEFlags::V | PTEFlags::U | PTEFlags::W;
            if !pte.flags().contains(required) {
                return -1;
            }

            let ppn = pte.ppn();
            let offset = va.page_offset();
            ppn.get_bytes_array()[offset] = _data as u8;
            0
        }
        2 => {
            crate::task::get_current_syscall_count(_id)
        }
        _ => -1
    }
}

// YOUR JOB: Implement mmap.
pub fn sys_mmap(_start: usize, _len: usize, _prot: usize) -> isize {
    trace!("kernel: sys_mmap");
    current_task_mmap(_start, _len, _prot)
}

// YOUR JOB: Implement munmap.
pub fn sys_munmap(_start: usize, _len: usize) -> isize {
    trace!("kernel: sys_munmap");
    current_task_munmap(_start, _len)
}
/// change data segment size
pub fn sys_sbrk(size: i32) -> isize {
    trace!("kernel: sys_sbrk");
    if let Some(old_brk) = change_program_brk(size) {
        old_brk as isize
    } else {
        -1
    }
}
