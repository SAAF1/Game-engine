import sys,ctypes,numpy as np
L=ctypes.CDLL('./grid.so');fp=np.ctypeslib.ndpointer(np.float32,flags='C');f=ctypes.c_float
L.light.argtypes=[fp,ctypes.c_int,fp,f,f]
i=sys.argv[1];dense=float(sys.argv[2]);out=[]
for r in np.load(f'rho/{i}.npy',mmap_mode='r'):
    r=np.asarray(r,np.float32,order='C').copy();N=r.shape[0];p=np.empty((7,N,N),np.float32);L.light(r*np.float32(dense),N,p,.85,0.)
    o=np.empty((8,N,N),np.float32);o[:7]=p;o[7]=r.sum(2).T[::-1]*30/N;out.append(o)
np.save(f'rec/{i}.npy',np.array(out))
m=out[8][6]>.95;print(i,[round(float((out[8][d][m]/out[8][6][m]).mean()),2) for d in range(6)],[round(float((out[8][d][m]/out[8][6][m]).std()),2) for d in range(6)])
