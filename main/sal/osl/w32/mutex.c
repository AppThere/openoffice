/**************************************************************
 *
 * Licensed to the Apache Software Foundation (ASF) under one
 * or more contributor license agreements.  See the NOTICE file
 * distributed with this work for additional information
 * regarding copyright ownership.  The ASF licenses this file
 * to you under the Apache License, Version 2.0 (the
 * "License"); you may not use this file except in compliance
 * with the License.  You may obtain a copy of the License at
 *
 *   http://www.apache.org/licenses/LICENSE-2.0
 *
 * Unless required by applicable law or agreed to in writing,
 * software distributed under the License is distributed on an
 * "AS IS" BASIS, WITHOUT WARRANTIES OR CONDITIONS OF ANY
 * KIND, either express or implied.  See the License for the
 * specific language governing permissions and limitations
 * under the License.
 *
 *************************************************************/

#include "system.h"

#include <osl/mutex.h>
#include <osl/diagnose.h>

/*
	Implementation notes:
	The void* hidden by oslMutex points to a WIN32
	CRITICAL_SECTION structure.
*/

typedef struct _oslMutexImpl {
	CRITICAL_SECTION	m_Mutex;
	int 				m_Locks;
	DWORD				m_Owner;
	DWORD				m_Requests;
} oslMutexImpl;

/*****************************************************************************/
/* osl_createMutex */
/*****************************************************************************/
oslMutex SAL_CALL osl_createMutex(void)
{
	oslMutexImpl *pMutexImpl = (oslMutexImpl *)HeapAlloc(GetProcessHeap(), HEAP_ZERO_MEMORY, sizeof(oslMutexImpl));

	OSL_ASSERT(pMutexImpl); /* alloc successful? */
	if (pMutexImpl)
	{
		InitializeCriticalSection(&pMutexImpl->m_Mutex);
	}

	return (oslMutex)pMutexImpl;
}

/*****************************************************************************/
/* osl_destroyMutex */
/*****************************************************************************/
void SAL_CALL osl_destroyMutex(oslMutex Mutex)
{
	oslMutexImpl *pMutexImpl = (oslMutexImpl *)Mutex;

	if (pMutexImpl)
	{
		DeleteCriticalSection(&pMutexImpl->m_Mutex);
		HeapFree(GetProcessHeap(), 0, pMutexImpl);
	}
}

/*****************************************************************************/
/* osl_acquireMutex */
/*****************************************************************************/
sal_Bool SAL_CALL osl_acquireMutex(oslMutex Mutex)
{
	oslMutexImpl *pMutexImpl = (oslMutexImpl *)Mutex;

	OSL_ASSERT(Mutex);
	if (pMutexImpl)
	{
		EnterCriticalSection(&pMutexImpl->m_Mutex);
		return sal_True;
	}
	return sal_False;
}

/*****************************************************************************/
/* osl_tryToAcquireMutex */
/*****************************************************************************/
sal_Bool SAL_CALL osl_tryToAcquireMutex(oslMutex Mutex)
{
	oslMutexImpl *pMutexImpl = (oslMutexImpl *)Mutex;

	OSL_ASSERT(Mutex);
	if (pMutexImpl)
	{
		return (sal_Bool)(TryEnterCriticalSection(&pMutexImpl->m_Mutex) != FALSE);
	}
	return sal_False;
}

/*****************************************************************************/
/* osl_releaseMutex */
/*****************************************************************************/
sal_Bool SAL_CALL osl_releaseMutex(oslMutex Mutex)
{
	oslMutexImpl *pMutexImpl = (oslMutexImpl *)Mutex;

	OSL_ASSERT(Mutex);
	if (pMutexImpl)
	{
		LeaveCriticalSection(&pMutexImpl->m_Mutex);
		return sal_True;
	}
	return sal_False;
}

/*****************************************************************************/
/* osl_getGlobalMutex */
/*****************************************************************************/

/* initialized in dllentry.c */
oslMutex g_Mutex;

oslMutex * SAL_CALL osl_getGlobalMutex(void)
{
	return &g_Mutex;
}
